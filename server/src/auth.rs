use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Instant;

use axum::extract::{ConnectInfo, FromRef, FromRequestParts, Query, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::get;
use axum::{Json, Router};
use oauth2::basic::BasicClient;
use oauth2::{
    AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken, EndpointNotSet, EndpointSet,
    RedirectUrl, Scope, TokenResponse, TokenUrl,
};
use serde::Deserialize;
use tokio::sync::Mutex;
use tower_sessions::Session;

use sequoia_home_shared::UserInfo;

use crate::config::Environment;
use crate::runtime_config::get_effective_runtime_config;
use crate::state::AppState;

const DISCORD_AUTH_URL: &str = "https://discord.com/api/oauth2/authorize";
const DISCORD_TOKEN_URL: &str = "https://discord.com/api/oauth2/token";
const DISCORD_API_BASE: &str = "https://discord.com/api/v10";
const SESSION_USER_KEY: &str = "discord_id";

const RATE_LIMIT_MAX_REQUESTS: u32 = 10;
const RATE_LIMIT_WINDOW_SECS: u64 = 60;

/// Build the OAuth2 client from config values.
pub fn build_oauth_client(
    client_id: &str,
    client_secret: &str,
    redirect_uri: &str,
) -> BasicClient<EndpointSet, EndpointNotSet, EndpointNotSet, EndpointNotSet, EndpointSet> {
    BasicClient::new(ClientId::new(client_id.to_string()))
        .set_client_secret(ClientSecret::new(client_secret.to_string()))
        .set_auth_uri(AuthUrl::new(DISCORD_AUTH_URL.to_string()).expect("Invalid auth URL"))
        .set_token_uri(TokenUrl::new(DISCORD_TOKEN_URL.to_string()).expect("Invalid token URL"))
        .set_redirect_uri(RedirectUrl::new(redirect_uri.to_string()).expect("Invalid redirect URI"))
}

pub fn router(environment: Environment) -> Router<AppState> {
    let rate_limiter = Arc::new(Mutex::new(HashMap::<IpAddr, Vec<Instant>>::new()));

    let mut router = Router::new()
        .route("/discord", get(discord_login))
        .route("/callback", get(discord_callback))
        .route("/me", get(get_me))
        .route("/logout", axum::routing::post(logout))
        .route_layer(middleware::from_fn_with_state(
            rate_limiter,
            rate_limit_middleware,
        ));

    if !environment.is_production() {
        router = router.route("/dev-login", axum::routing::post(dev_login));
    }

    router
}

// ─── Rate limiting middleware ────────────────────────────────────

async fn rate_limit_middleware(
    State(limiter): State<Arc<Mutex<HashMap<IpAddr, Vec<Instant>>>>>,
    request: axum::extract::Request,
    next: Next,
) -> Response {
    let ip = request
        .extensions()
        .get::<ConnectInfo<std::net::SocketAddr>>()
        .map(|ci| ci.0.ip())
        .unwrap_or(IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED));

    let now = Instant::now();
    let window = std::time::Duration::from_secs(RATE_LIMIT_WINDOW_SECS);

    {
        let mut map = limiter.lock().await;
        for timestamps in map.values_mut() {
            timestamps.retain(|t| now.duration_since(*t) < window);
        }
        map.retain(|_, timestamps| !timestamps.is_empty());

        let timestamps = map.entry(ip).or_default();

        if timestamps.len() >= RATE_LIMIT_MAX_REQUESTS as usize {
            return StatusCode::TOO_MANY_REQUESTS.into_response();
        }

        timestamps.push(now);
    }

    next.run(request).await
}

// ─── Handlers ────────────────────────────────────────────────────

/// GET /api/auth/discord — redirect to Discord OAuth
async fn discord_login(
    State(state): State<AppState>,
    session: Session,
) -> Result<impl IntoResponse, StatusCode> {
    let (auth_url, csrf_token) = state
        .oauth_client
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new("identify".to_string()))
        .add_scope(Scope::new("guilds.members.read".to_string()))
        .url();

    session
        .insert("csrf_token", csrf_token.secret().clone())
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Redirect::temporary(auth_url.as_str()))
}

#[derive(Deserialize)]
struct CallbackParams {
    code: String,
    state: String,
}

/// GET /api/auth/callback — exchange code, fetch user, upsert, redirect
async fn discord_callback(
    State(state): State<AppState>,
    session: Session,
    Query(params): Query<CallbackParams>,
) -> Result<impl IntoResponse, StatusCode> {
    // Validate CSRF
    let stored_csrf: Option<String> = session.get("csrf_token").await.unwrap_or(None);
    session.remove::<String>("csrf_token").await.ok();

    if stored_csrf.as_deref() != Some(&params.state) {
        return Err(StatusCode::BAD_REQUEST);
    }

    // Exchange code for token
    let http_client = reqwest::Client::new();
    let token_result = state
        .oauth_client
        .exchange_code(AuthorizationCode::new(params.code))
        .request_async(&http_client)
        .await
        .map_err(|e| {
            tracing::error!("Token exchange failed: {e}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    let access_token = token_result.access_token().secret().clone();

    // Fetch Discord user
    let discord_user: DiscordUser = http_client
        .get(format!("{DISCORD_API_BASE}/users/@me"))
        .bearer_auth(&access_token)
        .send()
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?
        .json()
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;

    // Fetch guild member roles
    let roles: Vec<String> = if !state.discord_guild_id.is_empty() {
        let resp = http_client
            .get(format!(
                "{DISCORD_API_BASE}/users/@me/guilds/{}/member",
                state.discord_guild_id
            ))
            .bearer_auth(&access_token)
            .send()
            .await;

        match resp {
            Ok(r) if r.status().is_success() => r
                .json::<GuildMember>()
                .await
                .map(|m| m.roles)
                .unwrap_or_default(),
            _ => vec![],
        }
    } else {
        vec![]
    };

    let avatar_url = discord_user.avatar.map(|hash| {
        format!(
            "https://cdn.discordapp.com/avatars/{}/{hash}.png?size=128",
            discord_user.id
        )
    });

    let roles_json = serde_json::to_value(&roles).unwrap_or_default();

    // Upsert user
    sqlx::query(
        "INSERT INTO users (discord_id, username, avatar_url, roles, last_login)
         VALUES ($1, $2, $3, $4, now())
         ON CONFLICT (discord_id) DO UPDATE SET
            username = EXCLUDED.username,
            avatar_url = EXCLUDED.avatar_url,
            roles = EXCLUDED.roles,
            last_login = now()",
    )
    .bind(&discord_user.id)
    .bind(&discord_user.username)
    .bind(&avatar_url)
    .bind(&roles_json)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to upsert user: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    session
        .cycle_id()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Store user ID in session
    session
        .insert(SESSION_USER_KEY, &discord_user.id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Redirect::temporary(&format!(
        "{}/guides",
        state.frontend_url
    )))
}

/// GET /api/auth/me — return current user or 401
async fn get_me(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<UserInfo>, StatusCode> {
    let discord_id: String = session
        .get(SESSION_USER_KEY)
        .await
        .unwrap_or(None)
        .ok_or(StatusCode::UNAUTHORIZED)?;

    let user = lookup_user(&state, &discord_id).await?;
    Ok(Json(user))
}

/// POST /api/auth/logout — destroy session
async fn logout(session: Session) -> StatusCode {
    session.flush().await.ok();
    StatusCode::OK
}

/// POST /api/auth/dev-login — dev-only: create a fake user with editor perms.
/// Only registered in Development environment.
async fn dev_login(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<UserInfo>, StatusCode> {
    let dev_id = "dev-user-0";
    let dev_username = "DevEditor";

    let fake_roles = serde_json::json!(["dev-editor-role"]);
    sqlx::query(
        "INSERT INTO users (discord_id, username, avatar_url, roles, last_login)
         VALUES ($1, $2, NULL, $3, now())
         ON CONFLICT (discord_id) DO UPDATE SET
            username = EXCLUDED.username,
            roles = EXCLUDED.roles,
            last_login = now()",
    )
    .bind(dev_id)
    .bind(dev_username)
    .bind(&fake_roles)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to upsert dev user: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    session
        .cycle_id()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    session
        .insert(SESSION_USER_KEY, dev_id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    tracing::info!("Dev login: created session for {dev_username}");
    Ok(Json(UserInfo {
        discord_id: dev_id.to_string(),
        username: dev_username.to_string(),
        avatar_url: None,
        can_edit: true,
    }))
}

// ─── Auth extractor ──────────────────────────────────────────────

/// Extractor that reads session, looks up user, and checks editor role.
pub struct AuthUser {
    pub info: UserInfo,
}

impl<S> FromRequestParts<S> for AuthUser
where
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = StatusCode;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let session = Session::from_request_parts(parts, state)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let discord_id: String = session
            .get(SESSION_USER_KEY)
            .await
            .unwrap_or(None)
            .ok_or(StatusCode::UNAUTHORIZED)?;

        let app_state = AppState::from_ref(state);
        let info = lookup_user(&app_state, &discord_id).await?;
        Ok(AuthUser { info })
    }
}

// ─── Helpers ─────────────────────────────────────────────────────

async fn lookup_user(state: &AppState, discord_id: &str) -> Result<UserInfo, StatusCode> {
    let row = sqlx::query_as::<_, UserRow>(
        "SELECT discord_id, username, avatar_url, roles FROM users WHERE discord_id = $1",
    )
    .bind(discord_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to query user: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?
    .ok_or(StatusCode::UNAUTHORIZED)?;

    let user_roles: Vec<String> = serde_json::from_value(row.roles.clone()).unwrap_or_default();
    let (runtime_config, _) = get_effective_runtime_config(state).await?;

    // In dev mode (no guild configured), grant edit to everyone.
    // In production, check if user has any of the configured editor role IDs.
    let can_edit = if runtime_config.editor_role_ids.is_empty() && state.discord_guild_id.is_empty()
    {
        true
    } else {
        runtime_config
            .editor_role_ids
            .iter()
            .any(|role_id| user_roles.contains(role_id))
    };

    Ok(UserInfo {
        discord_id: row.discord_id,
        username: row.username,
        avatar_url: row.avatar_url,
        can_edit,
    })
}

#[derive(sqlx::FromRow)]
struct UserRow {
    discord_id: String,
    username: String,
    avatar_url: Option<String>,
    roles: serde_json::Value,
}

#[derive(Deserialize)]
struct DiscordUser {
    id: String,
    username: String,
    avatar: Option<String>,
}

#[derive(Deserialize)]
struct GuildMember {
    roles: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_oauth_client_produces_discord_authorize_url() {
        let client = build_oauth_client("client-id", "client-secret", "https://example.com/cb");
        let (url, _) = client
            .authorize_url(CsrfToken::new_random)
            .add_scope(Scope::new("identify".to_string()))
            .url();

        let url = url.as_str();
        assert!(url.starts_with("https://discord.com/api/oauth2/authorize"));
        assert!(url.contains("client_id=client-id"));
        assert!(url.contains("scope=identify"));
        assert!(url.contains("redirect_uri=https%3A%2F%2Fexample.com%2Fcb"));
    }

    #[test]
    fn build_oauth_client_panics_for_invalid_redirect_uri() {
        let panic = std::panic::catch_unwind(|| {
            build_oauth_client("client-id", "client-secret", "not-a-valid-uri");
        });
        assert!(panic.is_err());
    }
}
