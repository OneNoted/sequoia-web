mod config;
mod routes;
mod services;
mod state;

use axum::Router;
use axum::routing::get;
use sqlx::postgres::PgPoolOptions;
use tower_http::cors::CorsLayer;
use tower_http::services::ServeDir;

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

    // Run migrations
    tracing::info!("Running migrations...");
    let migration_sql = include_str!("../migrations/001_player_data.sql");
    sqlx::query(migration_sql)
        .execute(&db)
        .await
        .expect("Failed to run migrations");

    let state = AppState { db: db.clone() };

    // Start background poller
    let poll_db = db.clone();
    let poll_interval = config.poll_interval_secs;
    tokio::spawn(async move {
        services::player_poller::start_poller(poll_db, poll_interval).await;
    });

    // Build router
    let api_routes = Router::new()
        .route("/players", get(routes::get_players))
        .route("/players/{username}", get(routes::get_player));

    let app = Router::new()
        .nest("/api", api_routes)
        .fallback_service(ServeDir::new(&config.client_dist_dir))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let addr = format!("0.0.0.0:{}", config.port);
    tracing::info!("Server listening on {addr}");
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
