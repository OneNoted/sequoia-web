mod auth;
mod config;
mod internal;
mod items;
mod routes;
mod runtime_config;
mod services;
mod state;
mod wiki;

use axum::extract::DefaultBodyLimit;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};
use sqlx::postgres::PgPoolOptions;
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_sessions::cookie::time::Duration;
use tower_sessions::cookie::{Key, SameSite};
use tower_sessions::{Expiry, SessionManagerLayer};
use tower_sessions_sqlx_store::PostgresStore;

use crate::config::Config;
use crate::runtime_config::DiscordRuntimeConfigFallback;
use crate::state::AppState;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "sequoia_home_server=info,tower_http=info".into()),
        )
        .init();

    let config = Config::from_env();
    let is_prod = config.environment.is_production();

    if !config.discord_redirect_uri.contains("/api/auth/callback") {
        tracing::warn!(
            "DISCORD_REDIRECT_URI does not point to /api/auth/callback: {}",
            config.discord_redirect_uri
        );
    }

    // Connect to Postgres
    let db = PgPoolOptions::new()
        .max_connections(5)
        .connect(&config.database_url)
        .await
        .expect("Failed to connect to database");

    // Run migrations (split on ';' since sqlx doesn't support multi-statement queries)
    tracing::info!("Running migrations...");
    for migration in &[
        include_str!("../migrations/001_player_data.sql"),
        include_str!("../migrations/002_users.sql"),
        include_str!("../migrations/003_wiki.sql"),
        include_str!("../migrations/004_wynn_items.sql"),
        include_str!("../migrations/005_aspect_icons.sql"),
        include_str!("../migrations/006_guide_command_audit.sql"),
        include_str!("../migrations/007_player_poller_state.sql"),
        include_str!("../migrations/008_crafting_data.sql"),
        include_str!("../migrations/009_builder_datasets.sql"),
        include_str!("../migrations/010_discord_runtime_config.sql"),
    ] {
        for statement in migration.split(';') {
            let trimmed = statement.trim();
            if trimmed.is_empty() {
                continue;
            }
            sqlx::query(trimmed)
                .execute(&db)
                .await
                .expect("Failed to run migration");
        }
    }

    // Session store
    let session_store = PostgresStore::new(db.clone());
    session_store
        .migrate()
        .await
        .expect("Failed to migrate session store");
    let session_key = Key::try_from(config.session_secret.as_bytes())
        .expect("SESSION_SECRET must be at least 64 bytes to sign session cookies");

    let session_layer = SessionManagerLayer::new(session_store)
        .with_signed(session_key)
        .with_expiry(Expiry::OnInactivity(Duration::days(7)))
        .with_secure(is_prod)
        .with_same_site(SameSite::Lax)
        .with_http_only(true);

    // OAuth client
    let oauth_client = auth::build_oauth_client(
        &config.discord_client_id,
        &config.discord_client_secret,
        &config.discord_redirect_uri,
    );

    // Ensure upload directory exists
    tokio::fs::create_dir_all(&config.upload_dir)
        .await
        .expect("Failed to create upload directory");

    let state = AppState {
        db: db.clone(),
        oauth_client,
        discord_guild_id: config.discord_guild_id.clone(),
        runtime_config_fallback: DiscordRuntimeConfigFallback {
            guild_id: config.discord_guild_id.clone(),
            editor_role_ids: config.editor_role_ids.clone(),
            guides_channel_ids: config.guides_channel_ids.clone(),
            audit_channel_id: config.audit_channel_id.clone(),
        },
        frontend_url: config.frontend_url.clone(),
        internal_bot_token: config.internal_bot_token.clone(),
        upload_dir: config.upload_dir.clone(),
        environment: config.environment,
    };

    // Start background pollers
    let poll_db = db.clone();
    let poll_interval = config.poll_interval_secs;
    tokio::spawn(async move {
        services::player_poller::start_poller(poll_db, poll_interval).await;
    });

    let sync_db = db.clone();
    tokio::spawn(async move {
        services::item_syncer::start_syncer(sync_db).await;
    });

    // CORS
    let cors_layer = if is_prod {
        CorsLayer::new()
            .allow_origin(
                config
                    .frontend_url
                    .parse::<HeaderValue>()
                    .expect("Invalid FRONTEND_URL for CORS origin"),
            )
            .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
            .allow_headers([
                axum::http::header::CONTENT_TYPE,
                axum::http::header::AUTHORIZATION,
            ])
            .allow_credentials(true)
    } else {
        CorsLayer::permissive()
    };

    // Health endpoint
    let health_db = db.clone();

    // Build router
    let api_routes = Router::new()
        .route("/players", get(routes::get_players))
        .route("/players/{username}", get(routes::get_player))
        .nest("/auth", auth::router(config.environment))
        .nest("/wiki", wiki::router())
        .nest("/guides", wiki::router())
        .nest("/internal", internal::router())
        .route("/items", get(items::search_items))
        .route("/items/all", get(items::get_all_items))
        .route("/items/{name}", get(items::get_item))
        .route("/aspects", get(items::search_aspects))
        .route("/crafting/recipes", get(items::get_crafting_recipes))
        .route(
            "/crafting/ingredients",
            get(items::get_crafting_ingredients),
        )
        .route("/builder/tomes", get(items::get_builder_tomes))
        .route("/builder/aspects", get(items::get_builder_aspects))
        .route("/builder/atree", get(items::get_builder_atree))
        .route("/builder/sets", get(items::get_builder_sets))
        .route("/builder/majids", get(items::get_builder_majids))
        .route("/builder/wb-map", get(items::get_builder_wb_map))
        .route(
            "/health",
            get(move || {
                let db = health_db.clone();
                async move { health_check(db).await }
            }),
        )
        .layer(middleware::from_fn_with_state(
            config.frontend_url.clone(),
            enforce_same_origin_for_writes,
        ));

    // SPA fallback: serve index.html for all non-API, non-asset routes
    let index_path = format!("{}/index.html", &config.client_dist_dir);
    let spa_fallback = ServeDir::new(&config.client_dist_dir).fallback(ServeFile::new(&index_path));

    let app = Router::new()
        .nest("/api", api_routes)
        .fallback_service(spa_fallback)
        .layer(middleware::from_fn_with_state(is_prod, security_headers))
        .layer(DefaultBodyLimit::max(10 * 1024 * 1024))
        .layer(cors_layer)
        .layer(session_layer)
        .with_state(state);

    let addr = format!("0.0.0.0:{}", config.port);
    tracing::info!(
        "Server listening on {addr} (environment: {:?})",
        config.environment
    );
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn security_headers(
    axum::extract::State(is_prod): axum::extract::State<bool>,
    request: axum::extract::Request,
    next: Next,
) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();

    headers.insert("x-frame-options", HeaderValue::from_static("DENY"));
    headers.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        "referrer-policy",
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    if is_prod {
        headers.insert(
            "strict-transport-security",
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        );
    }

    response
}

async fn enforce_same_origin_for_writes(
    axum::extract::State(frontend_origin): axum::extract::State<String>,
    request: axum::extract::Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let method = request.method();
    let is_write = matches!(
        method,
        &Method::POST | &Method::PUT | &Method::PATCH | &Method::DELETE
    );
    if !is_write {
        return Ok(next.run(request).await);
    }

    if let Some(fetch_site) = request.headers().get("sec-fetch-site") {
        let fetch_site = fetch_site.to_str().map_err(|_| StatusCode::FORBIDDEN)?;
        if fetch_site.eq_ignore_ascii_case("cross-site") {
            return Err(StatusCode::FORBIDDEN);
        }
    }

    if let Some(origin) = request.headers().get(header::ORIGIN) {
        let origin = origin.to_str().map_err(|_| StatusCode::FORBIDDEN)?;
        if origin != frontend_origin {
            return Err(StatusCode::FORBIDDEN);
        }
    }

    Ok(next.run(request).await)
}

async fn health_check(db: sqlx::PgPool) -> axum::response::Result<Json<serde_json::Value>> {
    sqlx::query("SELECT 1")
        .execute(&db)
        .await
        .map_err(|_| axum::http::StatusCode::SERVICE_UNAVAILABLE)?;

    Ok(Json(serde_json::json!({ "status": "ok" })))
}
