use std::env;

pub struct Config {
    pub database_url: String,
    pub port: u16,
    pub client_dist_dir: String,
    pub poll_interval_secs: u64,
    // Discord OAuth
    pub discord_client_id: String,
    pub discord_client_secret: String,
    pub discord_redirect_uri: String,
    pub discord_guild_id: String,
    // Session
    pub session_secret: String,
    // Editor role IDs (comma-separated)
    pub editor_role_ids: Vec<String>,
    // Frontend URL for redirects (e.g. http://localhost:5000 in dev)
    pub frontend_url: String,
    // Directory for uploaded images
    pub upload_dir: String,
}

impl Config {
    pub fn from_env() -> Self {
        let editor_role_ids = env::var("EDITOR_ROLE_IDS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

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
                .unwrap_or(3600),
            discord_client_id: env::var("DISCORD_CLIENT_ID")
                .unwrap_or_default(),
            discord_client_secret: env::var("DISCORD_CLIENT_SECRET")
                .unwrap_or_default(),
            discord_redirect_uri: env::var("DISCORD_REDIRECT_URI")
                .unwrap_or_else(|_| "http://localhost:3000/api/auth/callback".into()),
            discord_guild_id: env::var("DISCORD_GUILD_ID")
                .unwrap_or_default(),
            session_secret: env::var("SESSION_SECRET")
                .unwrap_or_else(|_| "change-me-in-production-this-is-64-bytes-long-secret-key-value!".into()),
            editor_role_ids,
            frontend_url: env::var("FRONTEND_URL")
                .unwrap_or_else(|_| "http://localhost:5000".into()),
            upload_dir: env::var("UPLOAD_DIR")
                .unwrap_or_else(|_| "./uploads".into()),
        }
    }
}
