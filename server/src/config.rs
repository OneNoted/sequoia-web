use std::env;

pub struct Config {
    pub database_url: String,
    pub port: u16,
    pub client_dist_dir: String,
    pub poll_interval_secs: u64,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            database_url: env::var("DATABASE_URL")
                .unwrap_or_else(|_| "postgres://sequoia:sequoia@localhost:5432/sequoia".into()),
            port: env::var("PORT")
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(3000),
            client_dist_dir: env::var("CLIENT_DIST_DIR")
                .unwrap_or_else(|_| "../client/dist".into()),
            poll_interval_secs: env::var("POLL_INTERVAL_SECS")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(3600), // 1 hour
        }
    }
}
