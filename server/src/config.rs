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
    // Guides channel IDs (comma-separated)
    pub guides_channel_ids: Vec<String>,
    // Audit channel ID
    pub audit_channel_id: Option<String>,
    // Frontend URL for redirects (e.g. http://localhost:5000 in dev)
    pub frontend_url: String,
    // Static bearer token used by internal bot APIs
    pub internal_bot_token: String,
    // Directory for uploaded images
    pub upload_dir: String,
    // Runtime environment
    pub environment: Environment,
}

const DEFAULT_SESSION_SECRET: &str =
    "change-me-in-production-this-is-a-longer-64-byte-minimum-secret-key-value!";

impl Config {
    pub fn from_env() -> Self {
        let editor_role_ids = parse_string_list(&env::var("EDITOR_ROLE_IDS").unwrap_or_default());
        let guides_channel_ids =
            parse_string_list(&env::var("GUIDES_CHANNEL_IDS").unwrap_or_default());

        let environment = parse_environment(&env::var("ENVIRONMENT").unwrap_or_default());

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
                .unwrap_or(15 * 60),
            discord_client_id: env::var("DISCORD_CLIENT_ID").unwrap_or_default(),
            discord_client_secret: env::var("DISCORD_CLIENT_SECRET").unwrap_or_default(),
            discord_redirect_uri: env::var("DISCORD_REDIRECT_URI")
                .unwrap_or_else(|_| "http://localhost:3000/api/auth/callback".into()),
            discord_guild_id: env::var("DISCORD_GUILD_ID").unwrap_or_default(),
            session_secret: env::var("SESSION_SECRET")
                .unwrap_or_else(|_| DEFAULT_SESSION_SECRET.into()),
            editor_role_ids,
            guides_channel_ids,
            audit_channel_id: parse_optional_string(
                &env::var("AUDIT_CHANNEL_ID").unwrap_or_default(),
            ),
            frontend_url: env::var("FRONTEND_URL")
                .unwrap_or_else(|_| "http://localhost:5000".into()),
            internal_bot_token: env::var("INTERNAL_BOT_TOKEN").unwrap_or_default(),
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
        if !self.frontend_url.starts_with("https://") {
            errors.push("FRONTEND_URL must start with https:// in production");
        }
        if self.internal_bot_token.is_empty() {
            errors.push("INTERNAL_BOT_TOKEN is required in production");
        }

        if !errors.is_empty() {
            panic!(
                "Production configuration validation failed:\n  - {}",
                errors.join("\n  - ")
            );
        }
    }
}

fn parse_string_list(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn parse_optional_string(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn parse_environment(raw: &str) -> Environment {
    match raw {
        "production" | "Production" => Environment::Production,
        _ => Environment::Development,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_production_config() -> Config {
        Config {
            database_url: "postgres://example".to_string(),
            port: 3000,
            client_dist_dir: "../client/dist".to_string(),
            poll_interval_secs: 15 * 60,
            discord_client_id: "client-id".to_string(),
            discord_client_secret: "client-secret".to_string(),
            discord_redirect_uri: "https://example.com/callback".to_string(),
            discord_guild_id: "guild-id".to_string(),
            session_secret: "a".repeat(64),
            editor_role_ids: vec!["role-1".to_string()],
            guides_channel_ids: vec!["channel-1".to_string()],
            audit_channel_id: Some("audit-1".to_string()),
            frontend_url: "https://example.com".to_string(),
            internal_bot_token: "internal-token".to_string(),
            upload_dir: "./uploads".to_string(),
            environment: Environment::Production,
        }
    }

    #[test]
    fn parse_string_list_trims_and_drops_empty_values() {
        let roles = parse_string_list(" role-a,role-b ,, role-c, ");
        assert_eq!(roles, vec!["role-a", "role-b", "role-c"]);
    }

    #[test]
    fn parse_string_list_empty_input_returns_empty_vec() {
        assert!(parse_string_list("").is_empty());
    }

    #[test]
    fn parse_optional_string_trims_and_handles_blank() {
        assert_eq!(parse_optional_string("  value "), Some("value".to_string()));
        assert_eq!(parse_optional_string(""), None);
    }

    #[test]
    fn parse_environment_recognizes_production_case_variants() {
        assert_eq!(parse_environment("production"), Environment::Production);
        assert_eq!(parse_environment("Production"), Environment::Production);
        assert_eq!(parse_environment("prod"), Environment::Development);
    }

    #[test]
    fn validate_production_accepts_valid_values() {
        let cfg = base_production_config();
        cfg.validate_production();
    }

    #[test]
    fn validate_production_rejects_non_https_frontend_url() {
        let mut cfg = base_production_config();
        cfg.frontend_url = "http://localhost:5000".to_string();

        let panic = std::panic::catch_unwind(|| cfg.validate_production()).unwrap_err();
        let panic_msg = match panic.downcast_ref::<String>() {
            Some(s) => s.clone(),
            None => panic
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .unwrap_or_default(),
        };
        assert!(panic_msg.contains("FRONTEND_URL must start with https:// in production"));
    }

    #[test]
    fn validate_production_rejects_default_session_secret() {
        let mut cfg = base_production_config();
        cfg.session_secret = DEFAULT_SESSION_SECRET.to_string();

        let panic = std::panic::catch_unwind(|| cfg.validate_production()).unwrap_err();
        let panic_msg = match panic.downcast_ref::<String>() {
            Some(s) => s.clone(),
            None => panic
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .unwrap_or_default(),
        };
        assert!(panic_msg.contains(
            "SESSION_SECRET must be set to a unique value of at least 64 bytes in production"
        ));
    }

    #[test]
    fn validate_production_allows_empty_editor_role_fallbacks() {
        let mut cfg = base_production_config();
        cfg.editor_role_ids.clear();
        cfg.validate_production();
    }
}
