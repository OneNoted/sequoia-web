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
    pub database_max_connections: u32,
    pub database_min_connections: u32,
    pub port: u16,
    pub client_dist_dir: String,
    pub guild_poll_interval_secs: u64,
    pub player_full_sweep_interval_secs: u64,
    pub scrape_timezone: String,
    pub player_successes_per_minute: u32,
    pub player_attempts_per_minute: u32,
    pub player_max_concurrency: usize,
    pub player_max_retries: u32,
    pub retention_days: u32,
    pub retention_hour_local: u32,
    pub retention_minute_local: u32,
    pub frontend_url: Option<String>,
    pub environment: Environment,
}

impl Config {
    pub fn from_env() -> Self {
        let environment = parse_environment(&env::var("ENVIRONMENT").unwrap_or_default());

        let frontend_url = env::var("FRONTEND_URL")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());

        Self {
            database_url: env::var("DATABASE_URL")
                .unwrap_or_else(|_| "postgres://sequoia:sequoia@localhost:5432/sequoia_web".into()),
            database_max_connections: parse_u32_env("DATABASE_MAX_CONNECTIONS", 20, 1),
            database_min_connections: parse_u32_env("DATABASE_MIN_CONNECTIONS", 5, 0),
            port: env::var("PORT")
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(3000),
            client_dist_dir: env::var("CLIENT_DIST_DIR").unwrap_or_else(|_| "./dist".into()),
            guild_poll_interval_secs: parse_u64_env("GUILD_POLL_INTERVAL_SECS", 15 * 60, 60),
            player_full_sweep_interval_secs: parse_u64_env(
                "PLAYER_FULL_SWEEP_INTERVAL_SECS",
                60 * 60,
                60,
            ),
            scrape_timezone: env::var("SCRAPE_TIMEZONE")
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "Europe/Stockholm".to_string()),
            player_successes_per_minute: parse_u32_env("PLAYER_SUCCESSES_PER_MINUTE", 30, 1),
            player_attempts_per_minute: parse_u32_env("PLAYER_ATTEMPTS_PER_MINUTE", 45, 1),
            player_max_concurrency: parse_usize_env("PLAYER_MAX_CONCURRENCY", 8, 1),
            player_max_retries: parse_u32_env("PLAYER_MAX_RETRIES", 2, 0),
            retention_days: parse_u32_env("RETENTION_DAYS", 90, 1),
            retention_hour_local: env::var("RETENTION_HOUR_LOCAL")
                .ok()
                .and_then(|v| v.parse::<u32>().ok())
                .filter(|hour| *hour < 24)
                .unwrap_or(0),
            retention_minute_local: env::var("RETENTION_MINUTE_LOCAL")
                .ok()
                .and_then(|v| v.parse::<u32>().ok())
                .filter(|minute| *minute < 60)
                .unwrap_or(5),
            frontend_url,
            environment,
        }
        .normalized()
    }

    fn normalized(mut self) -> Self {
        if self.database_min_connections > self.database_max_connections {
            self.database_min_connections = self.database_max_connections;
        }
        self
    }
}

fn parse_environment(raw: &str) -> Environment {
    match raw {
        "production" | "Production" => Environment::Production,
        _ => Environment::Development,
    }
}

fn parse_u64_env(key: &str, default: u64, min_value: u64) -> u64 {
    env::var(key)
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .map(|v| v.max(min_value))
        .unwrap_or(default)
}

fn parse_u32_env(key: &str, default: u32, min_value: u32) -> u32 {
    env::var(key)
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .map(|v| v.max(min_value))
        .unwrap_or(default)
}

fn parse_usize_env(key: &str, default: usize, min_value: usize) -> usize {
    env::var(key)
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .map(|v| v.max(min_value))
        .unwrap_or(default)
}
