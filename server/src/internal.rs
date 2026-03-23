use axum::extract::{FromRef, FromRequestParts, Path, Query, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;

use sequoia_home_shared::{
    DiscordRuntimeConfigSource, GetDiscordRuntimeConfigResponse, GuideActor, GuideArticleDetail,
    GuideArticleSummary, GuideRevision, InternalCreateGuideRequest, InternalUpdateGuideRequest,
    ReplaceDiscordRuntimeConfigRequest, SiteHealthResponse, SiteStatusResponse,
};

use crate::runtime_config::{get_effective_runtime_config, replace_runtime_config};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/discord-config",
            get(get_discord_config).put(put_discord_config),
        )
        .nest("/guides", guides_router())
        .nest("/site", site_router())
}

fn guides_router() -> Router<AppState> {
    Router::new()
        .route("/articles", get(list_guides).post(create_guide))
        .route("/articles/{slug}", get(get_guide).put(update_guide))
        .route("/articles/{slug}/revisions", get(get_revisions))
}

fn site_router() -> Router<AppState> {
    Router::new()
        .route("/health", get(site_health))
        .route("/status", get(site_status))
}

#[derive(Deserialize)]
struct ListParams {
    category: Option<String>,
}

struct InternalAuth;

impl<S> FromRequestParts<S> for InternalAuth
where
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = StatusCode;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let app_state = AppState::from_ref(state);
        let expected = app_state.internal_bot_token.as_str();
        if expected.is_empty() {
            return Err(StatusCode::UNAUTHORIZED);
        }

        let auth_header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or(StatusCode::UNAUTHORIZED)?;

        let provided = auth_header
            .strip_prefix("Bearer ")
            .ok_or(StatusCode::UNAUTHORIZED)?;

        if provided != expected {
            return Err(StatusCode::FORBIDDEN);
        }

        Ok(Self)
    }
}

async fn list_guides(
    _auth: InternalAuth,
    State(state): State<AppState>,
    Query(params): Query<ListParams>,
) -> Result<Json<Vec<GuideArticleSummary>>, StatusCode> {
    let rows = if let Some(cat) = &params.category {
        sqlx::query_as::<_, ArticleSummaryRow>(
            "SELECT a.id, a.slug, a.title, a.category, a.updated_at,
                    u.username AS author_name, u.avatar_url AS author_avatar
             FROM wiki_articles a
             JOIN users u ON u.discord_id = a.author_discord_id
             WHERE a.category = $1
             ORDER BY a.updated_at DESC",
        )
        .bind(cat)
        .fetch_all(&state.db)
        .await
    } else {
        sqlx::query_as::<_, ArticleSummaryRow>(
            "SELECT a.id, a.slug, a.title, a.category, a.updated_at,
                    u.username AS author_name, u.avatar_url AS author_avatar
             FROM wiki_articles a
             JOIN users u ON u.discord_id = a.author_discord_id
             ORDER BY a.updated_at DESC",
        )
        .fetch_all(&state.db)
        .await
    }
    .map_err(|e| {
        tracing::error!("Failed to list guides: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let guides = rows.into_iter().map(GuideArticleSummary::from).collect();
    Ok(Json(guides))
}

async fn get_guide(
    _auth: InternalAuth,
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Json<GuideArticleDetail>, StatusCode> {
    let row = sqlx::query_as::<_, ArticleDetailRow>(
        "SELECT a.id, a.slug, a.title, a.content, a.category,
                a.author_discord_id, a.created_at, a.updated_at,
                u.username AS author_name, u.avatar_url AS author_avatar
         FROM wiki_articles a
         JOIN users u ON u.discord_id = a.author_discord_id
         WHERE a.slug = $1",
    )
    .bind(&slug)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to get guide: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?
    .ok_or(StatusCode::NOT_FOUND)?;

    Ok(Json(row.into()))
}

async fn create_guide(
    _auth: InternalAuth,
    State(state): State<AppState>,
    Json(body): Json<InternalCreateGuideRequest>,
) -> Result<Json<GuideArticleDetail>, StatusCode> {
    let (runtime_config, _) = get_effective_runtime_config(&state).await?;
    if !can_actor_edit(
        &runtime_config.editor_role_ids,
        &state.discord_guild_id,
        &body.actor.roles,
    ) {
        insert_audit(
            &state,
            &body.actor,
            &body.command,
            None,
            "create",
            "forbidden",
            Some("actor lacks editor role"),
        )
        .await;
        return Err(StatusCode::FORBIDDEN);
    }

    upsert_actor(&state, &body.actor).await?;

    let slug = generate_slug(&body.article.title);
    let final_slug = ensure_unique_slug(&state, &slug).await?;

    let row = sqlx::query_as::<_, ArticleDetailRow>(
        "INSERT INTO wiki_articles (slug, title, content, category, author_discord_id)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id, slug, title, content, category, author_discord_id,
                   created_at, updated_at,
                   $6::text AS author_name, $7::text AS author_avatar",
    )
    .bind(&final_slug)
    .bind(&body.article.title)
    .bind(&body.article.content)
    .bind(&body.article.category)
    .bind(&body.actor.discord_id)
    .bind(&body.actor.username)
    .bind(&body.actor.avatar_url)
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to create guide: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    insert_audit(
        &state,
        &body.actor,
        &body.command,
        Some(&row.slug),
        "create",
        "success",
        None,
    )
    .await;

    Ok(Json(row.into()))
}

async fn update_guide(
    _auth: InternalAuth,
    State(state): State<AppState>,
    Path(slug): Path<String>,
    Json(body): Json<InternalUpdateGuideRequest>,
) -> Result<Json<GuideArticleDetail>, StatusCode> {
    let (runtime_config, _) = get_effective_runtime_config(&state).await?;
    if !can_actor_edit(
        &runtime_config.editor_role_ids,
        &state.discord_guild_id,
        &body.actor.roles,
    ) {
        insert_audit(
            &state,
            &body.actor,
            &body.command,
            Some(&slug),
            "update",
            "forbidden",
            Some("actor lacks editor role"),
        )
        .await;
        return Err(StatusCode::FORBIDDEN);
    }

    upsert_actor(&state, &body.actor).await?;

    let current = sqlx::query_as::<_, ArticleContentRow>(
        "SELECT id, content FROM wiki_articles WHERE slug = $1",
    )
    .bind(&slug)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to find guide for update: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let Some(current) = current else {
        insert_audit(
            &state,
            &body.actor,
            &body.command,
            Some(&slug),
            "update",
            "not_found",
            Some("guide not found"),
        )
        .await;
        return Err(StatusCode::NOT_FOUND);
    };

    sqlx::query(
        "INSERT INTO wiki_revisions (article_id, content, editor_discord_id)
         VALUES ($1, $2, $3)",
    )
    .bind(current.id)
    .bind(&current.content)
    .bind(&body.actor.discord_id)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to create revision: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let row = sqlx::query_as::<_, ArticleDetailRow>(
        "UPDATE wiki_articles SET
            title = COALESCE($2, title),
            content = COALESCE($3, content),
            category = COALESCE($4, category),
            updated_at = now()
         WHERE slug = $1
         RETURNING id, slug, title, content, category, author_discord_id,
                   created_at, updated_at,
                   (SELECT username FROM users WHERE discord_id = author_discord_id) AS author_name,
                   (SELECT avatar_url FROM users WHERE discord_id = author_discord_id) AS author_avatar",
    )
    .bind(&slug)
    .bind(&body.article.title)
    .bind(&body.article.content)
    .bind(&body.article.category)
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to update guide: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    insert_audit(
        &state,
        &body.actor,
        &body.command,
        Some(&row.slug),
        "update",
        "success",
        None,
    )
    .await;

    Ok(Json(row.into()))
}

async fn get_revisions(
    _auth: InternalAuth,
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Json<Vec<GuideRevision>>, StatusCode> {
    let rows = sqlx::query_as::<_, RevisionRow>(
        "SELECT r.id, r.content, r.created_at, u.username AS editor_name
         FROM wiki_revisions r
         JOIN wiki_articles a ON a.id = r.article_id
         JOIN users u ON u.discord_id = r.editor_discord_id
         WHERE a.slug = $1
         ORDER BY r.created_at DESC",
    )
    .bind(&slug)
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to get guide revisions: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let revisions = rows.into_iter().map(GuideRevision::from).collect();
    Ok(Json(revisions))
}

async fn site_health(
    _auth: InternalAuth,
    State(state): State<AppState>,
) -> (StatusCode, Json<SiteHealthResponse>) {
    let healthy = sqlx::query("SELECT 1").execute(&state.db).await.is_ok();
    if healthy {
        (
            StatusCode::OK,
            Json(SiteHealthResponse {
                status: "ok".to_string(),
            }),
        )
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(SiteHealthResponse {
                status: "degraded".to_string(),
            }),
        )
    }
}

async fn site_status(
    _auth: InternalAuth,
    State(state): State<AppState>,
) -> (StatusCode, Json<SiteStatusResponse>) {
    let guides_count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM wiki_articles")
        .fetch_one(&state.db)
        .await;
    let users_count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users")
        .fetch_one(&state.db)
        .await;

    match (guides_count, users_count) {
        (Ok(guides), Ok(users)) => (
            StatusCode::OK,
            Json(SiteStatusResponse {
                status: "ok".to_string(),
                environment: environment_label(state.environment).to_string(),
                guides_count: guides,
                users_count: users,
                db_ok: true,
            }),
        ),
        _ => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(SiteStatusResponse {
                status: "degraded".to_string(),
                environment: environment_label(state.environment).to_string(),
                guides_count: 0,
                users_count: 0,
                db_ok: false,
            }),
        ),
    }
}

async fn get_discord_config(
    _auth: InternalAuth,
    State(state): State<AppState>,
) -> Result<Json<GetDiscordRuntimeConfigResponse>, StatusCode> {
    let (config, source) = get_effective_runtime_config(&state).await?;
    Ok(Json(GetDiscordRuntimeConfigResponse { config, source }))
}

async fn put_discord_config(
    _auth: InternalAuth,
    State(state): State<AppState>,
    Json(body): Json<ReplaceDiscordRuntimeConfigRequest>,
) -> Result<Json<GetDiscordRuntimeConfigResponse>, StatusCode> {
    let config = replace_runtime_config(&state, &body).await?;
    Ok(Json(GetDiscordRuntimeConfigResponse {
        config,
        source: DiscordRuntimeConfigSource::Database,
    }))
}

fn can_actor_edit(editor_role_ids: &[String], discord_guild_id: &str, roles: &[String]) -> bool {
    if editor_role_ids.is_empty() && discord_guild_id.is_empty() {
        return true;
    }

    editor_role_ids
        .iter()
        .any(|role_id| roles.contains(role_id))
}

fn environment_label(env: crate::config::Environment) -> &'static str {
    if env.is_production() {
        "production"
    } else {
        "development"
    }
}

async fn upsert_actor(state: &AppState, actor: &GuideActor) -> Result<(), StatusCode> {
    let roles_json = serde_json::to_value(&actor.roles).map_err(|e| {
        tracing::error!("Failed to encode actor roles: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    sqlx::query(
        "INSERT INTO users (discord_id, username, avatar_url, roles, last_login)
         VALUES ($1, $2, $3, $4, now())
         ON CONFLICT (discord_id) DO UPDATE SET
            username = EXCLUDED.username,
            avatar_url = EXCLUDED.avatar_url,
            roles = EXCLUDED.roles,
            last_login = now()",
    )
    .bind(&actor.discord_id)
    .bind(&actor.username)
    .bind(&actor.avatar_url)
    .bind(roles_json)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to upsert actor: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(())
}

async fn insert_audit(
    state: &AppState,
    actor: &GuideActor,
    command: &str,
    target_slug: Option<&str>,
    action: &str,
    result: &str,
    error: Option<&str>,
) {
    let query_result = sqlx::query(
        "INSERT INTO guide_command_audit
         (discord_user_id, discord_username, command, target_slug, action, result, error)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(&actor.discord_id)
    .bind(&actor.username)
    .bind(command)
    .bind(target_slug)
    .bind(action)
    .bind(result)
    .bind(error)
    .execute(&state.db)
    .await;

    if let Err(e) = query_result {
        tracing::warn!("Failed to insert guide command audit: {e}");
    }
}

fn generate_slug(title: &str) -> String {
    title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .chars()
        .take(80)
        .collect()
}

async fn ensure_unique_slug(state: &AppState, base: &str) -> Result<String, StatusCode> {
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM wiki_articles WHERE slug = $1)")
            .bind(base)
            .fetch_one(&state.db)
            .await
            .map_err(|e| {
                tracing::error!("Slug check failed: {e}");
                StatusCode::INTERNAL_SERVER_ERROR
            })?;

    if !exists {
        return Ok(base.to_string());
    }

    for i in 2..100 {
        let candidate = format!("{base}-{i}");
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM wiki_articles WHERE slug = $1)")
                .bind(&candidate)
                .fetch_one(&state.db)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        if !exists {
            return Ok(candidate);
        }
    }

    Err(StatusCode::CONFLICT)
}

#[derive(sqlx::FromRow)]
struct ArticleSummaryRow {
    id: i32,
    slug: String,
    title: String,
    category: String,
    updated_at: chrono::DateTime<chrono::Utc>,
    author_name: String,
    author_avatar: Option<String>,
}

impl From<ArticleSummaryRow> for GuideArticleSummary {
    fn from(r: ArticleSummaryRow) -> Self {
        Self {
            id: r.id,
            slug: r.slug,
            title: r.title,
            category: r.category,
            author_name: r.author_name,
            author_avatar: r.author_avatar,
            updated_at: r.updated_at.to_rfc3339(),
        }
    }
}

#[derive(sqlx::FromRow)]
struct ArticleDetailRow {
    id: i32,
    slug: String,
    title: String,
    content: String,
    category: String,
    author_discord_id: String,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
    author_name: String,
    author_avatar: Option<String>,
}

impl From<ArticleDetailRow> for GuideArticleDetail {
    fn from(r: ArticleDetailRow) -> Self {
        Self {
            id: r.id,
            slug: r.slug,
            title: r.title,
            content: r.content,
            category: r.category,
            author_discord_id: r.author_discord_id,
            author_name: r.author_name,
            author_avatar: r.author_avatar,
            created_at: r.created_at.to_rfc3339(),
            updated_at: r.updated_at.to_rfc3339(),
        }
    }
}

#[derive(sqlx::FromRow)]
struct ArticleContentRow {
    id: i32,
    content: String,
}

#[derive(sqlx::FromRow)]
struct RevisionRow {
    id: i32,
    content: String,
    created_at: chrono::DateTime<chrono::Utc>,
    editor_name: String,
}

impl From<RevisionRow> for GuideRevision {
    fn from(r: RevisionRow) -> Self {
        Self {
            id: r.id,
            content: r.content,
            editor_name: r.editor_name,
            created_at: r.created_at.to_rfc3339(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_slug_normalizes_whitespace_punctuation_and_case() {
        let slug = generate_slug("  Hello, Sequoia!  Guides  Page  ");
        assert_eq!(slug, "hello-sequoia-guides-page");
    }

    #[test]
    fn can_actor_edit_allows_matching_role() {
        let editor_roles = vec!["editor".to_string()];
        assert!(can_actor_edit(
            &editor_roles,
            "guild",
            &["editor".to_string()]
        ));
        assert!(!can_actor_edit(
            &editor_roles,
            "guild",
            &["member".to_string()]
        ));
    }

    #[test]
    fn can_actor_edit_allows_everyone_when_config_is_empty() {
        assert!(can_actor_edit(&[], "", &[]));
    }
}
