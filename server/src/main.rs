mod auth;
mod config;
mod items;
mod routes;
mod services;
mod state;
mod wiki;

use axum::Router;
use axum::routing::get;
use sqlx::postgres::PgPoolOptions;
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_sessions::cookie::time::Duration;
use tower_sessions::{Expiry, SessionManagerLayer};
use tower_sessions_sqlx_store::PostgresStore;

use crate::config::Config;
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
    session_store.migrate().await.expect("Failed to migrate session store");

    let session_layer = SessionManagerLayer::new(session_store)
        .with_expiry(Expiry::OnInactivity(Duration::days(7)))
        .with_secure(false); // set true in production behind HTTPS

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
        editor_role_ids: config.editor_role_ids.clone(),
        frontend_url: config.frontend_url.clone(),
        upload_dir: config.upload_dir.clone(),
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

    // Build router
    let api_routes = Router::new()
        .route("/players", get(routes::get_players))
        .route("/players/{username}", get(routes::get_player))
        .nest("/auth", auth::router())
        .nest("/wiki", wiki::router(&config.upload_dir))
        .route("/items", get(items::search_items))
        .route("/items/{name}", get(items::get_item))
        .route("/aspects", get(items::search_aspects));

    // SPA fallback: serve index.html for all non-API, non-asset routes
    let index_path = format!("{}/index.html", &config.client_dist_dir);
    let spa_fallback = ServeDir::new(&config.client_dist_dir)
        .fallback(ServeFile::new(&index_path));

    let app = Router::new()
        .nest("/api", api_routes)
        .fallback_service(spa_fallback)
        .layer(CorsLayer::permissive())
        .layer(session_layer)
        .with_state(state);

    let addr = format!("0.0.0.0:{}", config.port);
    tracing::info!("Server listening on {addr}");
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
