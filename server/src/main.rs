mod config;
mod routes;
mod services;
mod state;

use axum::routing::get;
use axum::{Json, Router};
use axum::{
    body::Body,
    http::{HeaderValue, StatusCode, header},
    response::Response,
};
use sqlx::postgres::PgPoolOptions;
use tower_http::compression::CompressionLayer;
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};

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

    let db = PgPoolOptions::new()
        .max_connections(config.database_max_connections)
        .min_connections(config.database_min_connections)
        .acquire_timeout(std::time::Duration::from_secs(10))
        .connect(&config.database_url)
        .await
        .expect("Failed to connect to database");

    tracing::info!("Running migrations...");
    for migration in &[
        include_str!("../migrations/001_player_data.sql"),
        include_str!("../migrations/007_player_poller_state.sql"),
        include_str!("../migrations/011_guild_snapshot.sql"),
        include_str!("../migrations/012_scrape_pipeline.sql"),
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

    let state = AppState { db: db.clone() };

    let poll_db = db.clone();
    let poller_config = services::player_poller::PollerConfig::from(&config);
    tokio::spawn(async move {
        services::player_poller::start_poller(poll_db, poller_config).await;
    });

    let health_db = db.clone();
    let api_routes = Router::new()
        .route("/players", get(routes::get_players))
        .route("/players/{username}", get(routes::get_player))
        .route(
            "/member-head/{username}/{uuid}/{size}",
            get(routes::get_member_head),
        )
        .route("/guild", get(routes::get_guild))
        .route("/scrape-status", get(routes::get_scrape_status))
        .route(
            "/guild/raid-completions",
            get(routes::get_guild_raid_completions),
        )
        .route(
            "/health",
            get(move || {
                let db = health_db.clone();
                async move { health_check(db).await }
            }),
        );

    let index_path = format!("{}/index.html", &config.client_dist_dir);
    let officers_toml_path = format!("{}/officers.toml", &config.client_dist_dir);
    let spa_fallback = ServeDir::new(&config.client_dist_dir).fallback(ServeFile::new(&index_path));

    let cors = if let Some(frontend_url) = &config.frontend_url {
        if config.environment.is_production() {
            match frontend_url.parse::<axum::http::HeaderValue>() {
                Ok(origin) => CorsLayer::new().allow_origin(origin),
                Err(_) => {
                    tracing::warn!("Invalid FRONTEND_URL value for CORS: {frontend_url}");
                    CorsLayer::permissive()
                }
            }
        } else {
            CorsLayer::permissive()
        }
    } else {
        CorsLayer::permissive()
    };

    let app = Router::new()
        .nest("/api", api_routes)
        .route(
            "/",
            get({
                let index_path = index_path.clone();
                move || serve_static_text_file(index_path.clone(), "text/html; charset=utf-8")
            }),
        )
        .route(
            "/index.html",
            get({
                let index_path = index_path.clone();
                move || serve_static_text_file(index_path.clone(), "text/html; charset=utf-8")
            }),
        )
        .route(
            "/officers.toml",
            get({
                let officers_toml_path = officers_toml_path.clone();
                move || {
                    serve_static_text_file(officers_toml_path.clone(), "text/x-toml; charset=utf-8")
                }
            }),
        )
        .fallback_service(spa_fallback)
        .layer(CompressionLayer::new())
        .layer(cors)
        .with_state(state);

    let addr = format!("0.0.0.0:{}", config.port);
    tracing::info!(
        "Server listening on {addr} (environment: {:?})",
        config.environment
    );
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn health_check(db: sqlx::PgPool) -> axum::response::Result<Json<serde_json::Value>> {
    sqlx::query("SELECT 1")
        .execute(&db)
        .await
        .map_err(|_| axum::http::StatusCode::SERVICE_UNAVAILABLE)?;

    Ok(Json(serde_json::json!({ "status": "ok" })))
}

async fn serve_static_text_file(
    path: String,
    content_type: &'static str,
) -> Result<Response, StatusCode> {
    let body = tokio::fs::read(path)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;

    let mut response = Response::new(Body::from(body));
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, max-age=0, must-revalidate"),
    );
    Ok(response)
}
