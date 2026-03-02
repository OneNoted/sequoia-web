mod legacy_commands;

use std::collections::HashSet;
use std::env;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::{Context, Result};
use serenity::all::{
    ChannelId, CreateMessage, EventHandler, GatewayIntents, GuildId, GuildMemberUpdateEvent,
    Member, Ready, RoleId, User, UserId,
};
use serenity::async_trait;
use serenity::prelude::{Client, Context as DiscordContext};
use sqlx::PgPool;

const HOURS_BEFORE_WARNING: i64 = 96;
const HOURS_BEFORE_ESCALATION: i64 = 168;
const ADVISORY_LOCK_KEY: i64 = 913_221_004;

#[derive(Clone)]
struct MonitorConfig {
    token: String,
    source_guild_id: GuildId,
    recruit_role_id: RoleId,
    promoted_role_ids: HashSet<RoleId>,
    warning_channel_id: ChannelId,
    escalation_channel_id: ChannelId,
    scan_interval: Duration,
    full_sync_interval: Duration,
}

impl MonitorConfig {
    fn from_env() -> Result<Self> {
        let token = env::var("DISCORD_BOT_TOKEN").context("DISCORD_BOT_TOKEN is required")?;
        let source_guild_id = parse_required_id::<GuildId>("DISCORD_SOURCE_GUILD_ID")?;
        let recruit_role_id = parse_required_id::<RoleId>("DISCORD_RECRUIT_ROLE_ID")?;
        let promoted_role_ids = parse_id_set::<RoleId>(&env::var("DISCORD_PROMOTED_ROLE_IDS")?)?;
        if promoted_role_ids.is_empty() {
            anyhow::bail!("DISCORD_PROMOTED_ROLE_IDS is required and must not be empty");
        }

        let warning_channel_id = parse_required_id::<ChannelId>("DISCORD_WARNING_CHANNEL_ID")?;
        let escalation_channel_id =
            parse_required_id::<ChannelId>("DISCORD_ESCALATION_CHANNEL_ID")?;

        let scan_interval_secs = env::var("RECRUIT_SCAN_INTERVAL_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(3600);
        let full_sync_interval_secs = env::var("RECRUIT_FULL_SYNC_INTERVAL_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(900);

        Ok(Self {
            token,
            source_guild_id,
            recruit_role_id,
            promoted_role_ids,
            warning_channel_id,
            escalation_channel_id,
            scan_interval: Duration::from_secs(scan_interval_secs.max(60)),
            full_sync_interval: Duration::from_secs(full_sync_interval_secs.max(60)),
        })
    }
}

#[derive(Clone)]
struct MonitorState {
    cfg: MonitorConfig,
    db: PgPool,
}

struct MonitorHandler {
    state: Arc<MonitorState>,
    tasks_started: Arc<AtomicBool>,
}

#[async_trait]
impl EventHandler for MonitorHandler {
    async fn ready(&self, ctx: DiscordContext, ready: Ready) {
        tracing::info!("Connected as {}", ready.user.tag());

        if self.tasks_started.swap(true, Ordering::SeqCst) {
            return;
        }

        let state_for_sync = self.state.clone();
        let http_for_sync = ctx.http.clone();
        tokio::spawn(async move {
            loop {
                if let Err(e) = full_sync_members(&http_for_sync, &state_for_sync).await {
                    tracing::error!("Recruit full sync failed: {e}");
                }
                tokio::time::sleep(state_for_sync.cfg.full_sync_interval).await;
            }
        });

        let state_for_scan = self.state.clone();
        let http_for_scan = ctx.http.clone();
        tokio::spawn(async move {
            loop {
                if let Err(e) = scan_and_send_alerts(&http_for_scan, &state_for_scan).await {
                    tracing::error!("Recruit alert scan failed: {e}");
                }
                tokio::time::sleep(state_for_scan.cfg.scan_interval).await;
            }
        });
    }

    async fn guild_member_addition(&self, _ctx: DiscordContext, new_member: Member) {
        if new_member.guild_id != self.state.cfg.source_guild_id {
            return;
        }

        if let Err(e) = upsert_member_state(
            &self.state.db,
            &self.state.cfg,
            new_member.user.id,
            &new_member.roles,
            joined_at_to_chrono(new_member.joined_at),
            chrono::Utc::now(),
        )
        .await
        {
            tracing::warn!("Failed to process guild_member_addition: {e}");
        }
    }

    async fn guild_member_update(
        &self,
        _ctx: DiscordContext,
        _old_if_available: Option<Member>,
        _new: Option<Member>,
        event: GuildMemberUpdateEvent,
    ) {
        if event.guild_id != self.state.cfg.source_guild_id {
            return;
        }

        if let Err(e) = upsert_member_state(
            &self.state.db,
            &self.state.cfg,
            event.user.id,
            &event.roles,
            Some(timestamp_to_chrono(event.joined_at)),
            chrono::Utc::now(),
        )
        .await
        {
            tracing::warn!("Failed to process guild_member_update: {e}");
        }
    }

    async fn guild_member_removal(
        &self,
        _ctx: DiscordContext,
        guild_id: GuildId,
        user: User,
        _member_data_if_available: Option<Member>,
    ) {
        if guild_id != self.state.cfg.source_guild_id {
            return;
        }

        if let Err(e) =
            mark_member_left(&self.state.db, guild_id, user.id, chrono::Utc::now()).await
        {
            tracing::warn!("Failed to process guild_member_removal: {e}");
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    if legacy_mode_enabled() {
        return legacy_commands::run().await;
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "sequoia_discord_bot=info,serenity=info".into()),
        )
        .init();

    let cfg = MonitorConfig::from_env()?;
    let database_url = env::var("BOT_DATABASE_URL")
        .or_else(|_| env::var("APP_DATABASE_URL"))
        .context("BOT_DATABASE_URL (or APP_DATABASE_URL) is required")?;

    let db = PgPool::connect(&database_url)
        .await
        .context("Failed to connect to monitor database")?;
    ensure_monitor_schema(&db).await?;

    let state = Arc::new(MonitorState {
        cfg: cfg.clone(),
        db,
    });

    let intents = GatewayIntents::GUILDS | GatewayIntents::GUILD_MEMBERS;

    let mut client = Client::builder(cfg.token, intents)
        .event_handler(MonitorHandler {
            state,
            tasks_started: Arc::new(AtomicBool::new(false)),
        })
        .await
        .context("Failed to create Discord client")?;

    client.start().await.context("Discord client failed")
}

fn legacy_mode_enabled() -> bool {
    env::var("BOT_ENABLE_LEGACY_COMMANDS")
        .ok()
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("yes"))
        .unwrap_or(false)
}

fn parse_required_id<T>(key: &str) -> Result<T>
where
    T: From<u64>,
{
    let raw = env::var(key).with_context(|| format!("{key} is required"))?;
    let parsed: u64 = raw
        .trim()
        .parse()
        .with_context(|| format!("{key} must be a numeric Discord snowflake"))?;
    Ok(T::from(parsed))
}

fn parse_id_set<T>(raw: &str) -> Result<HashSet<T>>
where
    T: From<u64> + Eq + std::hash::Hash,
{
    raw.split(',')
        .filter(|s| !s.trim().is_empty())
        .map(|id| {
            let parsed: u64 = id
                .trim()
                .parse()
                .with_context(|| format!("Invalid numeric ID: {}", id.trim()))?;
            Ok(T::from(parsed))
        })
        .collect()
}

async fn ensure_monitor_schema(db: &PgPool) -> Result<()> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS recruit_tracking_state (
            source_guild_id BIGINT NOT NULL,
            discord_user_id BIGINT NOT NULL,
            state TEXT NOT NULL CHECK (state IN ('recruit', 'promoted', 'other', 'left')),
            recruit_since TIMESTAMPTZ,
            promoted_at TIMESTAMPTZ,
            promoted_role_id BIGINT,
            last_synced_at TIMESTAMPTZ NOT NULL DEFAULT now(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
            PRIMARY KEY (source_guild_id, discord_user_id)
        )
        "#,
    )
    .execute(db)
    .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS recruit_alert_events (
            id BIGSERIAL PRIMARY KEY,
            source_guild_id BIGINT NOT NULL,
            discord_user_id BIGINT NOT NULL,
            cycle_started_at TIMESTAMPTZ NOT NULL,
            threshold_days INT NOT NULL CHECK (threshold_days IN (4, 7)),
            channel_id BIGINT NOT NULL,
            message_id BIGINT NOT NULL,
            sent_at TIMESTAMPTZ NOT NULL DEFAULT now(),
            UNIQUE (source_guild_id, discord_user_id, cycle_started_at, threshold_days)
        )
        "#,
    )
    .execute(db)
    .await?;

    sqlx::query(
        "CREATE INDEX IF NOT EXISTS idx_recruit_tracking_state_state_since ON recruit_tracking_state(state, recruit_since)",
    )
    .execute(db)
    .await?;

    sqlx::query(
        "CREATE INDEX IF NOT EXISTS idx_recruit_tracking_state_updated_desc ON recruit_tracking_state(source_guild_id, updated_at DESC)",
    )
    .execute(db)
    .await?;

    Ok(())
}

fn joined_at_to_chrono(
    ts: Option<serenity::model::Timestamp>,
) -> Option<chrono::DateTime<chrono::Utc>> {
    ts.map(timestamp_to_chrono)
}

fn timestamp_to_chrono(ts: serenity::model::Timestamp) -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::parse_from_rfc3339(&ts.to_string())
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .unwrap_or_else(|_| chrono::Utc::now())
}

#[derive(sqlx::FromRow)]
struct TrackingRow {
    state: String,
    recruit_since: Option<chrono::DateTime<chrono::Utc>>,
}

async fn upsert_member_state(
    db: &PgPool,
    cfg: &MonitorConfig,
    user_id: UserId,
    roles: &[RoleId],
    joined_at: Option<chrono::DateTime<chrono::Utc>>,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<()> {
    let source_guild_id = cfg.source_guild_id.get() as i64;
    let discord_user_id = user_id.get() as i64;

    let existing: Option<TrackingRow> = sqlx::query_as(
        "SELECT state, recruit_since FROM recruit_tracking_state WHERE source_guild_id = $1 AND discord_user_id = $2",
    )
    .bind(source_guild_id)
    .bind(discord_user_id)
    .fetch_optional(db)
    .await?;

    let has_recruit = roles.iter().any(|role_id| *role_id == cfg.recruit_role_id);
    let promoted_role = roles
        .iter()
        .copied()
        .find(|role_id| cfg.promoted_role_ids.contains(role_id));

    let (new_state, recruit_since, promoted_at, promoted_role_id) = if has_recruit {
        let recruit_since = if existing.as_ref().map(|r| r.state.as_str()) == Some("recruit") {
            existing
                .as_ref()
                .and_then(|r| r.recruit_since)
                .or(joined_at)
                .unwrap_or(now)
        } else {
            joined_at.unwrap_or(now)
        };

        (
            "recruit".to_string(),
            Some(recruit_since),
            None,
            None::<i64>,
        )
    } else if let Some(role_id) = promoted_role {
        (
            "promoted".to_string(),
            existing.as_ref().and_then(|r| r.recruit_since),
            Some(now),
            Some(role_id.get() as i64),
        )
    } else {
        (
            "other".to_string(),
            existing.as_ref().and_then(|r| r.recruit_since),
            None,
            None::<i64>,
        )
    };

    sqlx::query(
        r#"
        INSERT INTO recruit_tracking_state (
            source_guild_id,
            discord_user_id,
            state,
            recruit_since,
            promoted_at,
            promoted_role_id,
            last_synced_at,
            updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $7)
        ON CONFLICT (source_guild_id, discord_user_id) DO UPDATE SET
            state = EXCLUDED.state,
            recruit_since = EXCLUDED.recruit_since,
            promoted_at = EXCLUDED.promoted_at,
            promoted_role_id = EXCLUDED.promoted_role_id,
            last_synced_at = EXCLUDED.last_synced_at,
            updated_at = EXCLUDED.updated_at
        "#,
    )
    .bind(source_guild_id)
    .bind(discord_user_id)
    .bind(new_state)
    .bind(recruit_since)
    .bind(promoted_at)
    .bind(promoted_role_id)
    .bind(now)
    .execute(db)
    .await?;

    Ok(())
}

async fn mark_member_left(
    db: &PgPool,
    guild_id: GuildId,
    user_id: UserId,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<()> {
    sqlx::query(
        r#"
        INSERT INTO recruit_tracking_state (
            source_guild_id,
            discord_user_id,
            state,
            last_synced_at,
            updated_at
        )
        VALUES ($1, $2, 'left', $3, $3)
        ON CONFLICT (source_guild_id, discord_user_id) DO UPDATE SET
            state = 'left',
            promoted_at = NULL,
            promoted_role_id = NULL,
            last_synced_at = EXCLUDED.last_synced_at,
            updated_at = EXCLUDED.updated_at
        "#,
    )
    .bind(guild_id.get() as i64)
    .bind(user_id.get() as i64)
    .bind(now)
    .execute(db)
    .await?;

    Ok(())
}

async fn full_sync_members(http: &serenity::http::Http, state: &MonitorState) -> Result<()> {
    let guild_id = state.cfg.source_guild_id;
    let mut after: Option<UserId> = None;
    let mut seen_user_ids: Vec<i64> = Vec::new();
    let now = chrono::Utc::now();

    loop {
        let members = guild_id
            .members(http, Some(1000), after)
            .await
            .context("failed to fetch guild members for full sync")?;

        if members.is_empty() {
            break;
        }

        for member in &members {
            upsert_member_state(
                &state.db,
                &state.cfg,
                member.user.id,
                &member.roles,
                joined_at_to_chrono(member.joined_at),
                now,
            )
            .await?;
            seen_user_ids.push(member.user.id.get() as i64);
        }

        after = members.last().map(|member| member.user.id);
        if members.len() < 1000 {
            break;
        }
    }

    if seen_user_ids.is_empty() {
        sqlx::query(
            r#"
            UPDATE recruit_tracking_state
            SET state = 'left',
                last_synced_at = $2,
                updated_at = $2
            WHERE source_guild_id = $1
            "#,
        )
        .bind(guild_id.get() as i64)
        .bind(now)
        .execute(&state.db)
        .await?;
    } else {
        sqlx::query(
            r#"
            UPDATE recruit_tracking_state
            SET state = 'left',
                last_synced_at = $3,
                updated_at = $3
            WHERE source_guild_id = $1
              AND NOT (discord_user_id = ANY($2::bigint[]))
            "#,
        )
        .bind(guild_id.get() as i64)
        .bind(&seen_user_ids)
        .bind(now)
        .execute(&state.db)
        .await?;
    }

    tracing::info!(
        "Recruit full sync complete: synced_members={}",
        seen_user_ids.len()
    );
    Ok(())
}

#[derive(sqlx::FromRow)]
struct RecruitAlertCandidate {
    discord_user_id: i64,
    recruit_since: chrono::DateTime<chrono::Utc>,
}

async fn scan_and_send_alerts(http: &serenity::http::Http, state: &MonitorState) -> Result<()> {
    let locked: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock($1)")
        .bind(ADVISORY_LOCK_KEY)
        .fetch_one(&state.db)
        .await?;

    if !locked {
        return Ok(());
    }

    let result = scan_and_send_alerts_inner(http, state).await;

    let _ = sqlx::query_scalar::<_, bool>("SELECT pg_advisory_unlock($1)")
        .bind(ADVISORY_LOCK_KEY)
        .fetch_one(&state.db)
        .await;

    result
}

async fn scan_and_send_alerts_inner(
    http: &serenity::http::Http,
    state: &MonitorState,
) -> Result<()> {
    let source_guild_id = state.cfg.source_guild_id.get() as i64;
    let candidates: Vec<RecruitAlertCandidate> = sqlx::query_as(
        r#"
        SELECT discord_user_id, recruit_since
        FROM recruit_tracking_state
        WHERE source_guild_id = $1
          AND state = 'recruit'
          AND recruit_since IS NOT NULL
        "#,
    )
    .bind(source_guild_id)
    .fetch_all(&state.db)
    .await?;

    let now = chrono::Utc::now();

    for candidate in candidates {
        let elapsed = now.signed_duration_since(candidate.recruit_since);

        if elapsed.num_hours() >= HOURS_BEFORE_WARNING {
            maybe_send_threshold_alert(
                http,
                &state.db,
                source_guild_id,
                candidate.discord_user_id,
                candidate.recruit_since,
                4,
                state.cfg.warning_channel_id,
                "WARNING",
                elapsed.num_days(),
            )
            .await?;
        }

        if elapsed.num_hours() >= HOURS_BEFORE_ESCALATION {
            maybe_send_threshold_alert(
                http,
                &state.db,
                source_guild_id,
                candidate.discord_user_id,
                candidate.recruit_since,
                7,
                state.cfg.escalation_channel_id,
                "ESCALATION",
                elapsed.num_days(),
            )
            .await?;
        }
    }

    Ok(())
}

async fn maybe_send_threshold_alert(
    http: &serenity::http::Http,
    db: &PgPool,
    source_guild_id: i64,
    discord_user_id: i64,
    cycle_started_at: chrono::DateTime<chrono::Utc>,
    threshold_days: i32,
    channel_id: ChannelId,
    label: &str,
    elapsed_days: i64,
) -> Result<()> {
    let exists: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS(
            SELECT 1
            FROM recruit_alert_events
            WHERE source_guild_id = $1
              AND discord_user_id = $2
              AND cycle_started_at = $3
              AND threshold_days = $4
        )
        "#,
    )
    .bind(source_guild_id)
    .bind(discord_user_id)
    .bind(cycle_started_at)
    .bind(threshold_days)
    .fetch_one(db)
    .await?;

    if exists {
        return Ok(());
    }

    let content = format!(
        "[{label}] <@{discord_user_id}> is still recruit. recruit_since={} elapsed_days={elapsed_days}",
        cycle_started_at.to_rfc3339()
    );

    let message = channel_id
        .send_message(http, CreateMessage::new().content(content))
        .await
        .with_context(|| format!("failed to send {label} alert"))?;

    sqlx::query(
        r#"
        INSERT INTO recruit_alert_events (
            source_guild_id,
            discord_user_id,
            cycle_started_at,
            threshold_days,
            channel_id,
            message_id
        )
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (source_guild_id, discord_user_id, cycle_started_at, threshold_days)
        DO NOTHING
        "#,
    )
    .bind(source_guild_id)
    .bind(discord_user_id)
    .bind(cycle_started_at)
    .bind(threshold_days)
    .bind(channel_id.get() as i64)
    .bind(message.id.get() as i64)
    .execute(db)
    .await?;

    Ok(())
}
