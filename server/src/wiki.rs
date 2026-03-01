use axum::body::Body;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use tower_sessions::Session;

use sequoia_home_shared::{
    CreateArticleRequest, UpdateArticleRequest, WikiArticleDetail, WikiArticleSummary, WikiRevision,
};

use crate::auth::AuthUser;
use crate::state::AppState;

const SESSION_USER_KEY: &str = "discord_id";
const MAX_UPLOAD_SIZE: usize = 5 * 1024 * 1024; // 5 MB

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/articles", get(list_articles).post(create_article))
        .route("/articles/{slug}", get(get_article).put(update_article))
        .route("/articles/{slug}/revisions", get(get_revisions))
        .route("/upload", post(upload_image))
        .route("/uploads/{filename}", get(serve_upload))
}

// ─── Query params ────────────────────────────────────────────────

#[derive(Deserialize)]
struct ListParams {
    category: Option<String>,
}

// ─── Handlers ────────────────────────────────────────────────────

/// GET /api/wiki/articles?category= — list articles (requires login)
async fn list_articles(
    State(state): State<AppState>,
    session: Session,
    Query(params): Query<ListParams>,
) -> Result<Json<Vec<WikiArticleSummary>>, StatusCode> {
    require_login(&session).await?;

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
        tracing::error!("Failed to list articles: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let summaries = rows.into_iter().map(|r| r.into()).collect();
    Ok(Json(summaries))
}

/// GET /api/wiki/articles/{slug} — get article detail (requires login)
async fn get_article(
    State(state): State<AppState>,
    session: Session,
    Path(slug): Path<String>,
) -> Result<Json<WikiArticleDetail>, StatusCode> {
    require_login(&session).await?;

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
        tracing::error!("Failed to get article: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?
    .ok_or(StatusCode::NOT_FOUND)?;

    Ok(Json(row.into()))
}

/// POST /api/wiki/articles — create article (requires editor role)
async fn create_article(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<CreateArticleRequest>,
) -> Result<Json<WikiArticleDetail>, StatusCode> {
    if !auth.info.can_edit {
        return Err(StatusCode::FORBIDDEN);
    }

    let slug = generate_slug(&body.title);

    // Check for slug collision and append suffix if needed
    let final_slug = ensure_unique_slug(&state, &slug).await?;

    let row = sqlx::query_as::<_, ArticleDetailRow>(
        "INSERT INTO wiki_articles (slug, title, content, category, author_discord_id)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id, slug, title, content, category, author_discord_id,
                   created_at, updated_at,
                   $6::text AS author_name, $7::text AS author_avatar",
    )
    .bind(&final_slug)
    .bind(&body.title)
    .bind(&body.content)
    .bind(&body.category)
    .bind(&auth.info.discord_id)
    .bind(&auth.info.username)
    .bind(&auth.info.avatar_url)
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to create article: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(row.into()))
}

/// PUT /api/wiki/articles/{slug} — update article (requires editor role)
async fn update_article(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(slug): Path<String>,
    Json(body): Json<UpdateArticleRequest>,
) -> Result<Json<WikiArticleDetail>, StatusCode> {
    if !auth.info.can_edit {
        return Err(StatusCode::FORBIDDEN);
    }

    // Fetch current article for revision snapshot
    let current = sqlx::query_as::<_, ArticleContentRow>(
        "SELECT id, content FROM wiki_articles WHERE slug = $1",
    )
    .bind(&slug)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to find article for update: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?
    .ok_or(StatusCode::NOT_FOUND)?;

    // Snapshot current content as revision
    sqlx::query(
        "INSERT INTO wiki_revisions (article_id, content, editor_discord_id)
         VALUES ($1, $2, $3)",
    )
    .bind(current.id)
    .bind(&current.content)
    .bind(&auth.info.discord_id)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to create revision: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    // Update the article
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
    .bind(&body.title)
    .bind(&body.content)
    .bind(&body.category)
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to update article: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(row.into()))
}

/// GET /api/wiki/articles/{slug}/revisions — revision history (requires login)
async fn get_revisions(
    State(state): State<AppState>,
    session: Session,
    Path(slug): Path<String>,
) -> Result<Json<Vec<WikiRevision>>, StatusCode> {
    require_login(&session).await?;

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
        tracing::error!("Failed to get revisions: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let revisions = rows.into_iter().map(|r| r.into()).collect();
    Ok(Json(revisions))
}

/// POST /api/wiki/upload — upload an image (requires editor role)
async fn upload_image(
    State(state): State<AppState>,
    auth: AuthUser,
    mut multipart: Multipart,
) -> Result<Json<serde_json::Value>, StatusCode> {
    if !auth.info.can_edit {
        return Err(StatusCode::FORBIDDEN);
    }

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| StatusCode::BAD_REQUEST)?
    {
        if field.name() != Some("file") {
            continue;
        }

        let content_type = field
            .content_type()
            .ok_or(StatusCode::UNSUPPORTED_MEDIA_TYPE)?
            .to_string();

        let ext = match content_type.as_str() {
            "image/jpeg" => "jpg",
            "image/png" => "png",
            "image/gif" => "gif",
            "image/webp" => "webp",
            _ => return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE),
        };

        let data = field.bytes().await.map_err(|_| StatusCode::BAD_REQUEST)?;

        if data.len() > MAX_UPLOAD_SIZE {
            return Err(StatusCode::PAYLOAD_TOO_LARGE);
        }
        if !has_expected_image_signature(content_type.as_str(), &data) {
            return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
        }

        let filename = format!("{}.{ext}", uuid::Uuid::new_v4());
        let path = std::path::Path::new(&state.upload_dir).join(&filename);

        tokio::fs::write(&path, &data).await.map_err(|e| {
            tracing::error!("Failed to write upload: {e}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

        let url = format!("/api/guides/uploads/{filename}");
        return Ok(Json(serde_json::json!({ "url": url })));
    }

    Err(StatusCode::BAD_REQUEST)
}

/// GET /api/wiki/uploads/{filename} — serve uploaded file (requires login)
async fn serve_upload(
    State(state): State<AppState>,
    session: Session,
    Path(filename): Path<String>,
) -> Result<Response, StatusCode> {
    require_login(&session).await?;

    // Sanitize filename: reject path traversal
    if filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        return Err(StatusCode::BAD_REQUEST);
    }

    let path = std::path::Path::new(&state.upload_dir).join(&filename);
    let data = tokio::fs::read(&path)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;

    let content_type = match path.extension().and_then(|e| e.to_str()) {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("png") => "image/png",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        _ => "application/octet-stream",
    };

    Ok(axum::response::Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        .body(Body::from(data))
        .unwrap())
}

// ─── Helpers ─────────────────────────────────────────────────────

async fn require_login(session: &Session) -> Result<String, StatusCode> {
    session
        .get::<String>(SESSION_USER_KEY)
        .await
        .unwrap_or(None)
        .ok_or(StatusCode::UNAUTHORIZED)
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

fn has_expected_image_signature(content_type: &str, data: &[u8]) -> bool {
    match content_type {
        "image/jpeg" => data.starts_with(&[0xFF, 0xD8, 0xFF]),
        "image/png" => data.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
        "image/gif" => data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a"),
        "image/webp" => data.len() >= 12 && data.starts_with(b"RIFF") && &data[8..12] == b"WEBP",
        _ => false,
    }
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

// ─── DB row types ────────────────────────────────────────────────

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

impl From<ArticleSummaryRow> for WikiArticleSummary {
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

impl From<ArticleDetailRow> for WikiArticleDetail {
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

impl From<RevisionRow> for WikiRevision {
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
        let slug = generate_slug("  Hello, Sequoia!  Wiki  Page  ");
        assert_eq!(slug, "hello-sequoia-wiki-page");
    }

    #[test]
    fn generate_slug_truncates_to_80_characters() {
        let title = "a".repeat(120);
        let slug = generate_slug(&title);
        assert_eq!(slug.len(), 80);
        assert_eq!(slug, "a".repeat(80));
    }

    #[test]
    fn generate_slug_drops_non_alphanumeric_sequences() {
        let slug = generate_slug("A___B---C+++D");
        assert_eq!(slug, "a-b-c-d");
    }

    #[test]
    fn image_signature_checks_jpeg_png_gif_and_webp() {
        assert!(has_expected_image_signature(
            "image/jpeg",
            &[0xFF, 0xD8, 0xFF, 0x00]
        ));
        assert!(has_expected_image_signature(
            "image/png",
            &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00]
        ));
        assert!(has_expected_image_signature("image/gif", b"GIF89a1234"));
        assert!(has_expected_image_signature(
            "image/webp",
            b"RIFF1234WEBPpayload"
        ));
    }

    #[test]
    fn image_signature_rejects_wrong_or_short_signatures() {
        assert!(!has_expected_image_signature("image/jpeg", &[0x00, 0x01]));
        assert!(!has_expected_image_signature("image/webp", b"RIFF"));
        assert!(!has_expected_image_signature(
            "application/octet-stream",
            &[0xFF, 0xD8, 0xFF]
        ));
    }
}
