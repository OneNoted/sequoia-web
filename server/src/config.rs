use std::env;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Environment {
    Development,
    Production,
}

impl Environment {
    pub fn is_production(self) -> bool {
        self == Self::Production
    }
}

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
    // Runtime environment
    pub environment: Environment,
}

const DEFAULT_SESSION_SECRET: &str =
    "change-me-in-production-this-is-a-longer-64-byte-minimum-secret-key-value!";

impl Config {
    pub fn from_env() -> Self {
        let editor_role_ids = env::var("EDITOR_ROLE_IDS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let environment = match env::var("ENVIRONMENT").unwrap_or_default().as_str() {
            "production" | "Production" => Environment::Production,
            _ => Environment::Development,
        };

        let config = Self {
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
            discord_client_id: env::var("DISCORD_CLIENT_ID").unwrap_or_default(),
            discord_client_secret: env::var("DISCORD_CLIENT_SECRET").unwrap_or_default(),
            discord_redirect_uri: env::var("DISCORD_REDIRECT_URI")
                .unwrap_or_else(|_| "http://localhost:3000/api/auth/callback".into()),
            discord_guild_id: env::var("DISCORD_GUILD_ID").unwrap_or_default(),
            session_secret: env::var("SESSION_SECRET")
                .unwrap_or_else(|_| DEFAULT_SESSION_SECRET.into()),
            editor_role_ids,
            frontend_url: env::var("FRONTEND_URL")
                .unwrap_or_else(|_| "http://localhost:5000".into()),
            upload_dir: env::var("UPLOAD_DIR").unwrap_or_else(|_| "./uploads".into()),
            environment,
        };

        if config.session_secret.len() < 64 {
            panic!("SESSION_SECRET must be at least 64 bytes");
        }

        if environment.is_production() {
            config.validate_production();
        }

        config
    }

    fn validate_production(&self) {
        let mut errors = Vec::new();

        if self.session_secret == DEFAULT_SESSION_SECRET || self.session_secret.len() < 64 {
            errors.push(
                "SESSION_SECRET must be set to a unique value of at least 64 bytes in production",
            );
        }
        if self.discord_client_id.is_empty() {
            errors.push("DISCORD_CLIENT_ID is required in production");
        }
        if self.discord_client_secret.is_empty() {
            errors.push("DISCORD_CLIENT_SECRET is required in production");
        }
        if self.discord_guild_id.is_empty() {
            errors.push("DISCORD_GUILD_ID is required in production");
        }
        if self.editor_role_ids.is_empty() {
            errors.push("EDITOR_ROLE_IDS is required in production");
        }
        if !self.frontend_url.starts_with("https://") {
            errors.push("FRONTEND_URL must start with https:// in production");
        }

        if !errors.is_empty() {
            panic!(
                "Production configuration validation failed:\n  - {}",
                errors.join("\n  - ")
            );
        }
    }
}
