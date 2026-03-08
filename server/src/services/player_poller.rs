use anyhow::{Context, Result, anyhow};
use chrono::{
    DateTime, Duration as ChronoDuration, LocalResult, NaiveDateTime, TimeZone, Timelike, Utc,
};
use chrono_tz::Tz;
use futures::stream::{FuturesUnordered, StreamExt};
use serde::Deserialize;
use serde::Serialize;
use serde::de::DeserializeOwned;
use sqlx::PgPool;
use std::collections::{HashMap, HashSet, VecDeque};
use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::{RwLock, mpsc};

use crate::config::Config;

const WYNNCRAFT_API: &str = "https://api.wynncraft.com/v3";
const DEFAULT_RETRY_AFTER_SECS: u64 = 5;
const DEFAULT_GUILD_NAME: &str = "Sequoia";
const DEFAULT_GUILD_UUID: &str = "ee860b7c-9a1d-49cf-9f19-ab673ba0f23b";
const SWEEP_QUEUE_CAPACITY: usize = 64;
const RAID_LEADERBOARDS: &[&str] = &[
    "namelessSrGuilds",
    "colossusSrGuilds",
    "orphionSrGuilds",
    "grootslangSrGuilds",
];

#[derive(Clone, Debug)]
pub struct PollerConfig {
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
}

impl PollerConfig {
    fn normalized(mut self) -> Self {
        self.guild_poll_interval_secs = self.guild_poll_interval_secs.max(60);
        self.player_full_sweep_interval_secs = self.player_full_sweep_interval_secs.max(60);
        self.player_successes_per_minute = self.player_successes_per_minute.max(1);
        self.player_attempts_per_minute = self
            .player_attempts_per_minute
            .max(self.player_successes_per_minute)
            .max(1);
        self.player_max_concurrency = self.player_max_concurrency.max(1);
        self.retention_days = self.retention_days.max(1);
        self.retention_hour_local = self.retention_hour_local.min(23);
        self.retention_minute_local = self.retention_minute_local.min(59);
        self
    }
}

impl From<&Config> for PollerConfig {
    fn from(value: &Config) -> Self {
        Self {
            guild_poll_interval_secs: value.guild_poll_interval_secs,
            player_full_sweep_interval_secs: value.player_full_sweep_interval_secs,
            scrape_timezone: value.scrape_timezone.clone(),
            player_successes_per_minute: value.player_successes_per_minute,
            player_attempts_per_minute: value.player_attempts_per_minute,
            player_max_concurrency: value.player_max_concurrency,
            player_max_retries: value.player_max_retries,
            retention_days: value.retention_days,
            retention_hour_local: value.retention_hour_local,
            retention_minute_local: value.retention_minute_local,
        }
    }
}

#[derive(Default, Deserialize)]
struct GuildMembers {
    #[serde(default)]
    owner: HashMap<String, serde_json::Value>,
    #[serde(default)]
    chief: HashMap<String, serde_json::Value>,
    #[serde(default)]
    strategist: HashMap<String, serde_json::Value>,
    #[serde(default)]
    captain: HashMap<String, serde_json::Value>,
    #[serde(default)]
    recruiter: HashMap<String, serde_json::Value>,
    #[serde(default)]
    recruit: HashMap<String, serde_json::Value>,
}

#[derive(Default, Deserialize)]
struct GuildResponse {
    #[serde(default)]
    uuid: Option<String>,
    #[serde(default)]
    members: GuildMembers,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlayerResponse {
    uuid: String,
    #[serde(default)]
    playtime: Option<f64>,
    #[serde(default)]
    first_join: Option<String>,
    #[serde(default)]
    last_join: Option<String>,
    #[serde(default)]
    online: bool,
    #[serde(default)]
    server: Option<String>,
    #[serde(default)]
    global_data: serde_json::Value,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SweepKind {
    Full,
    Incremental,
}

#[derive(Clone, Copy, Debug)]
enum SweepSource {
    Startup,
    Hourly,
    GuildMembershipChange,
}

impl SweepSource {
    fn as_str(self) -> &'static str {
        match self {
            Self::Startup => "startup",
            Self::Hourly => "hourly_schedule",
            Self::GuildMembershipChange => "guild_membership_change",
        }
    }
}

#[derive(Clone, Debug)]
struct SweepJob {
    kind: SweepKind,
    source: SweepSource,
    requested_at: DateTime<Utc>,
    members: Vec<String>,
}

#[derive(Default)]
struct QueueCounters {
    active: AtomicBool,
    queued_jobs: AtomicUsize,
    queued_members: AtomicUsize,
}

#[derive(Clone)]
struct ScrapeStatusStore {
    db: PgPool,
    inner: Arc<RwLock<ScrapeStatusSnapshot>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScrapeStatusSnapshot {
    timezone: String,
    settings: ScrapeSettingsSnapshot,
    guild: GuildJobSnapshot,
    player: PlayerJobSnapshot,
    retention: RetentionJobSnapshot,
    updated_at: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScrapeSettingsSnapshot {
    guild_poll_interval_secs: u64,
    player_full_sweep_interval_secs: u64,
    player_successes_per_minute: u32,
    player_attempts_per_minute: u32,
    player_max_concurrency: usize,
    player_max_retries: u32,
    retention_days: u32,
    retention_hour_local: u32,
    retention_minute_local: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GuildJobSnapshot {
    next_run_at: Option<String>,
    last_started_at: Option<String>,
    last_finished_at: Option<String>,
    last_success_at: Option<String>,
    last_error: Option<String>,
    last_member_count: usize,
    last_added_members: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlayerJobSnapshot {
    active: bool,
    queued_jobs: usize,
    queued_members: usize,
    next_hourly_run_at: Option<String>,
    last_hourly_trigger_skipped_at: Option<String>,
    last_hourly_trigger_skipped_reason: Option<String>,
    last_started_at: Option<String>,
    last_finished_at: Option<String>,
    last_success_at: Option<String>,
    last_error: Option<String>,
    current_run: Option<PlayerRunProgressSnapshot>,
    last_run: Option<PlayerRunSummarySnapshot>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlayerRunProgressSnapshot {
    kind: SweepKind,
    source: String,
    requested_at: String,
    started_at: String,
    target_members: usize,
    processed_attempts: u32,
    succeeded: u32,
    failed: u32,
    retried: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlayerRunSummarySnapshot {
    kind: SweepKind,
    source: String,
    requested_at: String,
    started_at: String,
    finished_at: String,
    target_members: usize,
    processed_attempts: u32,
    succeeded: u32,
    failed: u32,
    retried: u32,
    used_fallback_roster: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RetentionJobSnapshot {
    next_run_at: Option<String>,
    last_started_at: Option<String>,
    last_finished_at: Option<String>,
    last_success_at: Option<String>,
    last_error: Option<String>,
    last_deleted: Option<RetentionDeletedCounts>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RetentionDeletedCounts {
    guild_snapshot_rows: u64,
    guild_metric_rows: u64,
    player_history_rows: u64,
}

struct FullSweepTargets {
    members: Vec<String>,
    used_fallback_roster: bool,
}

struct PlayerSweepProgress {
    processed_attempts: u32,
    succeeded: u32,
    failed: u32,
    retried: u32,
}

struct PlayerAttemptOutcome {
    username: String,
    attempt_number: u32,
    result: AttemptResult,
}

enum AttemptResult {
    Success {
        player: PlayerResponse,
        raw_payload: serde_json::Value,
    },
    RetryableFailure(String),
    PermanentFailure(String),
}

impl ScrapeStatusStore {
    async fn new(db: PgPool, config: &PollerConfig) -> Self {
        let snapshot = ScrapeStatusSnapshot {
            timezone: config.scrape_timezone.clone(),
            settings: ScrapeSettingsSnapshot {
                guild_poll_interval_secs: config.guild_poll_interval_secs,
                player_full_sweep_interval_secs: config.player_full_sweep_interval_secs,
                player_successes_per_minute: config.player_successes_per_minute,
                player_attempts_per_minute: config.player_attempts_per_minute,
                player_max_concurrency: config.player_max_concurrency,
                player_max_retries: config.player_max_retries,
                retention_days: config.retention_days,
                retention_hour_local: config.retention_hour_local,
                retention_minute_local: config.retention_minute_local,
            },
            guild: GuildJobSnapshot::default(),
            player: PlayerJobSnapshot::default(),
            retention: RetentionJobSnapshot::default(),
            updated_at: Some(Utc::now().to_rfc3339()),
        };

        let store = Self {
            db,
            inner: Arc::new(RwLock::new(snapshot)),
        };

        if let Err(e) = store.persist().await {
            tracing::warn!("Failed to persist initial scrape status: {e}");
        }

        store
    }

    async fn update<F>(&self, update_fn: F)
    where
        F: FnOnce(&mut ScrapeStatusSnapshot),
    {
        let snapshot = {
            let mut guard = self.inner.write().await;
            update_fn(&mut guard);
            guard.updated_at = Some(Utc::now().to_rfc3339());
            guard.clone()
        };

        if let Err(e) = self.persist_snapshot(&snapshot).await {
            tracing::warn!("Failed to persist scrape status update: {e}");
        }
    }

    async fn persist(&self) -> Result<()> {
        let snapshot = self.inner.read().await.clone();
        self.persist_snapshot(&snapshot).await
    }

    async fn persist_snapshot(&self, snapshot: &ScrapeStatusSnapshot) -> Result<()> {
        let value = serde_json::to_value(snapshot).context("failed to serialize scrape status")?;

        sqlx::query(
            r#"
            INSERT INTO scrape_status (id, status_json, updated_at)
            VALUES (1, $1, now())
            ON CONFLICT (id) DO UPDATE SET
                status_json = EXCLUDED.status_json,
                updated_at = now()
            "#,
        )
        .bind(value)
        .execute(&self.db)
        .await
        .context("failed to upsert scrape_status")?;

        Ok(())
    }
}

pub async fn start_poller(db: PgPool, config: PollerConfig) {
    let config = config.normalized();

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .expect("Failed to build HTTP client");

    let timezone = parse_timezone(&config.scrape_timezone);
    let status = ScrapeStatusStore::new(db.clone(), &config).await;

    let queue_counters = Arc::new(QueueCounters::default());
    let (sweep_tx, sweep_rx) = mpsc::channel::<SweepJob>(SWEEP_QUEUE_CAPACITY);

    let worker_client = client.clone();
    let worker_db = db.clone();
    let worker_config = config.clone();
    let worker_status = status.clone();
    let worker_counters = queue_counters.clone();
    tokio::spawn(async move {
        run_player_sweep_worker(
            worker_client,
            worker_db,
            worker_config,
            worker_status,
            worker_counters,
            sweep_rx,
        )
        .await;
    });

    if let Err(e) = run_guild_cycle(&client, &db, &status, &sweep_tx, &queue_counters, false).await
    {
        tracing::error!("Initial guild refresh failed: {e}");
    }

    if let Err(e) = enqueue_sweep_job(
        &sweep_tx,
        SweepJob {
            kind: SweepKind::Full,
            source: SweepSource::Startup,
            requested_at: Utc::now(),
            members: Vec::new(),
        },
        &queue_counters,
        &status,
    )
    .await
    {
        tracing::error!("Failed to enqueue startup full sweep: {e}");
    }

    let guild_client = client.clone();
    let guild_db = db.clone();
    let guild_status = status.clone();
    let guild_tx = sweep_tx.clone();
    let guild_counters = queue_counters.clone();
    let guild_config = config.clone();
    tokio::spawn(async move {
        run_guild_scheduler(
            guild_client,
            guild_db,
            guild_status,
            guild_tx,
            guild_counters,
            guild_config,
            timezone,
        )
        .await;
    });

    let player_status = status.clone();
    let player_tx = sweep_tx.clone();
    let player_counters = queue_counters.clone();
    let player_config = config.clone();
    tokio::spawn(async move {
        run_hourly_player_scheduler(
            player_status,
            player_tx,
            player_counters,
            player_config,
            timezone,
        )
        .await;
    });

    let retention_db = db.clone();
    let retention_status = status.clone();
    let retention_config = config;
    tokio::spawn(async move {
        run_retention_scheduler(retention_db, retention_status, retention_config, timezone).await;
    });

    std::future::pending::<()>().await;
}

async fn run_guild_scheduler(
    client: reqwest::Client,
    db: PgPool,
    status: ScrapeStatusStore,
    sweep_tx: mpsc::Sender<SweepJob>,
    queue_counters: Arc<QueueCounters>,
    config: PollerConfig,
    timezone: Tz,
) {
    let interval_minutes = ((config.guild_poll_interval_secs + 59) / 60).max(1) as u32;

    loop {
        let next_run = next_interval_boundary(Utc::now(), timezone, interval_minutes);
        status
            .update(|snapshot| {
                snapshot.guild.next_run_at = Some(next_run.to_rfc3339());
            })
            .await;

        sleep_until_utc(next_run).await;

        if let Err(e) =
            run_guild_cycle(&client, &db, &status, &sweep_tx, &queue_counters, true).await
        {
            tracing::error!("Guild scheduler cycle failed: {e}");
        }
    }
}

async fn run_hourly_player_scheduler(
    status: ScrapeStatusStore,
    sweep_tx: mpsc::Sender<SweepJob>,
    queue_counters: Arc<QueueCounters>,
    config: PollerConfig,
    timezone: Tz,
) {
    let interval_minutes = ((config.player_full_sweep_interval_secs + 59) / 60).max(1) as u32;

    loop {
        let next_run = next_interval_boundary(Utc::now(), timezone, interval_minutes);
        status
            .update(|snapshot| {
                snapshot.player.next_hourly_run_at = Some(next_run.to_rfc3339());
            })
            .await;

        sleep_until_utc(next_run).await;

        if queue_counters.active.load(Ordering::SeqCst) {
            let skipped_at = Utc::now().to_rfc3339();
            status
                .update(|snapshot| {
                    snapshot.player.last_hourly_trigger_skipped_at = Some(skipped_at);
                    snapshot.player.last_hourly_trigger_skipped_reason =
                        Some("player sweep already active".to_string());
                })
                .await;
            continue;
        }

        if let Err(e) = enqueue_sweep_job(
            &sweep_tx,
            SweepJob {
                kind: SweepKind::Full,
                source: SweepSource::Hourly,
                requested_at: Utc::now(),
                members: Vec::new(),
            },
            &queue_counters,
            &status,
        )
        .await
        {
            tracing::error!("Failed to enqueue hourly full sweep: {e}");
        }
    }
}

async fn run_retention_scheduler(
    db: PgPool,
    status: ScrapeStatusStore,
    config: PollerConfig,
    timezone: Tz,
) {
    loop {
        let next_run = next_daily_boundary(
            Utc::now(),
            timezone,
            config.retention_hour_local,
            config.retention_minute_local,
        );

        status
            .update(|snapshot| {
                snapshot.retention.next_run_at = Some(next_run.to_rfc3339());
            })
            .await;

        sleep_until_utc(next_run).await;

        let started_at = Utc::now().to_rfc3339();
        status
            .update(|snapshot| {
                snapshot.retention.last_started_at = Some(started_at);
                snapshot.retention.last_error = None;
            })
            .await;

        match run_retention_cycle(&db, config.retention_days).await {
            Ok(deleted) => {
                let finished_at = Utc::now().to_rfc3339();
                status
                    .update(|snapshot| {
                        snapshot.retention.last_finished_at = Some(finished_at.clone());
                        snapshot.retention.last_success_at = Some(finished_at);
                        snapshot.retention.last_deleted = Some(deleted);
                    })
                    .await;
            }
            Err(e) => {
                let finished_at = Utc::now().to_rfc3339();
                status
                    .update(|snapshot| {
                        snapshot.retention.last_finished_at = Some(finished_at);
                        snapshot.retention.last_error = Some(e.to_string());
                    })
                    .await;
                tracing::error!("Retention cycle failed: {e}");
            }
        }
    }
}

async fn run_retention_cycle(db: &PgPool, retention_days: u32) -> Result<RetentionDeletedCounts> {
    let retention_days = retention_days.max(1) as i32;

    let guild_snapshot_rows = sqlx::query(
        r#"
        DELETE FROM guild_snapshot
        WHERE updated_at < now() - make_interval(days => $1)
        "#,
    )
    .bind(retention_days)
    .execute(db)
    .await
    .context("failed to prune guild_snapshot")?
    .rows_affected();

    let guild_metric_rows = sqlx::query(
        r#"
        DELETE FROM guild_metrics
        WHERE updated_at < now() - make_interval(days => $1)
        "#,
    )
    .bind(retention_days)
    .execute(db)
    .await
    .context("failed to prune guild_metrics")?
    .rows_affected();

    let player_history_rows = sqlx::query(
        r#"
        DELETE FROM player_data_history
        WHERE scraped_at < now() - make_interval(days => $1)
        "#,
    )
    .bind(retention_days)
    .execute(db)
    .await
    .context("failed to prune player_data_history")?
    .rows_affected();

    Ok(RetentionDeletedCounts {
        guild_snapshot_rows,
        guild_metric_rows,
        player_history_rows,
    })
}

async fn run_guild_cycle(
    client: &reqwest::Client,
    db: &PgPool,
    status: &ScrapeStatusStore,
    sweep_tx: &mpsc::Sender<SweepJob>,
    queue_counters: &Arc<QueueCounters>,
    allow_incremental_trigger: bool,
) -> Result<()> {
    let started_at = Utc::now().to_rfc3339();
    status
        .update(|snapshot| {
            snapshot.guild.last_started_at = Some(started_at);
            snapshot.guild.last_error = None;
        })
        .await;

    let previous_members = load_latest_snapshot_members(db)
        .await
        .unwrap_or_else(|_| Vec::new());

    let guild_url = format!("{WYNNCRAFT_API}/guild/{DEFAULT_GUILD_NAME}?identifier=username");
    let guild_value = fetch_json_with_retry::<serde_json::Value>(client, &guild_url, 3)
        .await?
        .ok_or_else(|| anyhow!("guild endpoint unavailable: {guild_url}"))?;

    let guild: GuildResponse =
        serde_json::from_value(guild_value.clone()).context("failed to parse guild payload")?;

    store_guild_snapshot(db, &guild_value).await?;

    let guild_uuid = guild.uuid.as_deref().unwrap_or(DEFAULT_GUILD_UUID);
    if let Some(total_raids) = fetch_raid_completions(client, guild_uuid).await? {
        store_guild_metrics(db, total_raids).await?;
    } else {
        tracing::warn!("Raid leaderboard data unavailable; keeping previous raid metric");
    }

    let members = collect_member_names_from_parsed(&guild.members);
    let added_members = diff_new_members(&previous_members, &members);

    if allow_incremental_trigger && !added_members.is_empty() {
        enqueue_sweep_job(
            sweep_tx,
            SweepJob {
                kind: SweepKind::Incremental,
                source: SweepSource::GuildMembershipChange,
                requested_at: Utc::now(),
                members: added_members.clone(),
            },
            queue_counters,
            status,
        )
        .await?;
    }

    let finished_at = Utc::now().to_rfc3339();
    status
        .update(|snapshot| {
            snapshot.guild.last_finished_at = Some(finished_at.clone());
            snapshot.guild.last_success_at = Some(finished_at);
            snapshot.guild.last_member_count = members.len();
            snapshot.guild.last_added_members = if allow_incremental_trigger {
                added_members.len()
            } else {
                0
            };
        })
        .await;

    Ok(())
}

async fn run_player_sweep_worker(
    client: reqwest::Client,
    db: PgPool,
    config: PollerConfig,
    status: ScrapeStatusStore,
    queue_counters: Arc<QueueCounters>,
    mut rx: mpsc::Receiver<SweepJob>,
) {
    while let Some(job) = rx.recv().await {
        decrement_atomic(&queue_counters.queued_jobs, 1);
        if matches!(job.kind, SweepKind::Incremental) {
            decrement_atomic(&queue_counters.queued_members, job.members.len());
        }

        queue_counters.active.store(true, Ordering::SeqCst);
        sync_queue_status(&status, &queue_counters).await;

        let started_at = Utc::now();
        let started_at_rfc3339 = started_at.to_rfc3339();

        status
            .update(|snapshot| {
                snapshot.player.active = true;
                snapshot.player.last_started_at = Some(started_at_rfc3339.clone());
                snapshot.player.last_error = None;
                snapshot.player.current_run = Some(PlayerRunProgressSnapshot {
                    kind: job.kind,
                    source: job.source.as_str().to_string(),
                    requested_at: job.requested_at.to_rfc3339(),
                    started_at: started_at_rfc3339.clone(),
                    target_members: job.members.len(),
                    processed_attempts: 0,
                    succeeded: 0,
                    failed: 0,
                    retried: 0,
                });
            })
            .await;

        let sweep_result = execute_player_sweep(
            &client,
            &db,
            &config,
            &job,
            &status,
            started_at_rfc3339.clone(),
        )
        .await;

        queue_counters.active.store(false, Ordering::SeqCst);
        sync_queue_status(&status, &queue_counters).await;

        match sweep_result {
            Ok(summary) => {
                let finished_at = summary.finished_at.clone();
                status
                    .update(|snapshot| {
                        snapshot.player.active = false;
                        snapshot.player.last_finished_at = Some(finished_at.clone());
                        snapshot.player.last_success_at = Some(finished_at);
                        snapshot.player.current_run = None;
                        snapshot.player.last_run = Some(summary);
                    })
                    .await;
            }
            Err(e) => {
                let finished_at = Utc::now().to_rfc3339();
                status
                    .update(|snapshot| {
                        snapshot.player.active = false;
                        snapshot.player.last_finished_at = Some(finished_at);
                        snapshot.player.last_error = Some(e.to_string());
                        snapshot.player.current_run = None;
                    })
                    .await;
                tracing::error!("Player sweep failed: {e}");
            }
        }
    }

    tracing::error!("Player sweep worker exited: sweep channel closed");
}

async fn execute_player_sweep(
    client: &reqwest::Client,
    db: &PgPool,
    config: &PollerConfig,
    job: &SweepJob,
    status: &ScrapeStatusStore,
    started_at: String,
) -> Result<PlayerRunSummarySnapshot> {
    let (target_members, used_fallback_roster) = match job.kind {
        SweepKind::Full => {
            let targets = load_full_sweep_targets(client, db).await?;
            (targets.members, targets.used_fallback_roster)
        }
        SweepKind::Incremental => (normalize_usernames(job.members.clone()), false),
    };

    status
        .update(|snapshot| {
            if let Some(run) = &mut snapshot.player.current_run {
                run.target_members = target_members.len();
            }
        })
        .await;

    if target_members.is_empty() {
        return Ok(PlayerRunSummarySnapshot {
            kind: job.kind,
            source: job.source.as_str().to_string(),
            requested_at: job.requested_at.to_rfc3339(),
            started_at,
            finished_at: Utc::now().to_rfc3339(),
            target_members: 0,
            processed_attempts: 0,
            succeeded: 0,
            failed: 0,
            retried: 0,
            used_fallback_roster,
        });
    }

    let mut pending: VecDeque<String> = target_members.iter().cloned().collect();
    let mut attempts_by_user: HashMap<String, u32> = HashMap::new();
    let mut progress = PlayerSweepProgress {
        processed_attempts: 0,
        succeeded: 0,
        failed: 0,
        retried: 0,
    };

    while !pending.is_empty() {
        let window_started = Instant::now();
        let mut window_attempts = 0u32;
        let mut window_successes = 0u32;
        let mut in_flight = FuturesUnordered::new();

        loop {
            while can_dispatch_attempt(
                &pending,
                in_flight.len(),
                window_attempts,
                window_successes,
                config,
            ) {
                let username = pending
                    .pop_front()
                    .expect("pending queue checked for emptiness before pop");
                let attempt_number = attempts_by_user.entry(username.clone()).or_insert(0);
                *attempt_number += 1;

                window_attempts += 1;
                progress.processed_attempts += 1;

                in_flight.push(fetch_player_once(client.clone(), username, *attempt_number));
            }

            if in_flight.is_empty() {
                break;
            }

            let Some(outcome) = in_flight.next().await else {
                break;
            };

            match outcome.result {
                AttemptResult::Success {
                    player,
                    raw_payload,
                } => {
                    window_successes += 1;
                    progress.succeeded += 1;
                    if let Err(e) =
                        upsert_player(db, &outcome.username, &player, &raw_payload).await
                    {
                        tracing::warn!("Failed to upsert {}: {e}", outcome.username);
                        progress.failed += 1;
                    }
                }
                AttemptResult::RetryableFailure(err) => {
                    if outcome.attempt_number <= config.player_max_retries {
                        pending.push_back(outcome.username.clone());
                        progress.retried += 1;
                    } else {
                        tracing::warn!(
                            "Player {} exhausted retries (attempt {}): {}",
                            outcome.username,
                            outcome.attempt_number,
                            err
                        );
                        progress.failed += 1;
                    }
                }
                AttemptResult::PermanentFailure(err) => {
                    tracing::warn!(
                        "Player {} failed permanently (attempt {}): {}",
                        outcome.username,
                        outcome.attempt_number,
                        err
                    );
                    progress.failed += 1;
                }
            }

            if !can_dispatch_attempt(
                &pending,
                in_flight.len(),
                window_attempts,
                window_successes,
                config,
            ) && in_flight.is_empty()
            {
                break;
            }
        }

        status
            .update(|snapshot| {
                if let Some(run) = &mut snapshot.player.current_run {
                    run.processed_attempts = progress.processed_attempts;
                    run.succeeded = progress.succeeded;
                    run.failed = progress.failed;
                    run.retried = progress.retried;
                }
            })
            .await;

        if pending.is_empty() {
            break;
        }

        let elapsed = window_started.elapsed();
        if elapsed < Duration::from_secs(60) {
            tokio::time::sleep(Duration::from_secs(60) - elapsed).await;
        }
    }

    if matches!(job.kind, SweepKind::Full) {
        mark_inactive_members(db, &target_members).await?;
    }

    Ok(PlayerRunSummarySnapshot {
        kind: job.kind,
        source: job.source.as_str().to_string(),
        requested_at: job.requested_at.to_rfc3339(),
        started_at,
        finished_at: Utc::now().to_rfc3339(),
        target_members: target_members.len(),
        processed_attempts: progress.processed_attempts,
        succeeded: progress.succeeded,
        failed: progress.failed,
        retried: progress.retried,
        used_fallback_roster,
    })
}

fn can_dispatch_attempt(
    pending: &VecDeque<String>,
    in_flight_count: usize,
    attempts_in_window: u32,
    successes_in_window: u32,
    config: &PollerConfig,
) -> bool {
    if pending.is_empty() {
        return false;
    }

    if in_flight_count >= config.player_max_concurrency {
        return false;
    }

    if attempts_in_window >= config.player_attempts_per_minute {
        return false;
    }

    let remaining_success_budget = config
        .player_successes_per_minute
        .saturating_sub(successes_in_window);

    (in_flight_count as u32) < remaining_success_budget
}

async fn fetch_player_once(
    client: reqwest::Client,
    username: String,
    attempt_number: u32,
) -> PlayerAttemptOutcome {
    let url = format!("{WYNNCRAFT_API}/player/{username}");

    let result = match client.get(&url).send().await {
        Ok(response) if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS => {
            let delay = retry_after_delay(&response);
            tracing::warn!("HTTP 429 for {url}; retrying after {}s", delay.as_secs());
            tokio::time::sleep(delay).await;
            AttemptResult::RetryableFailure("upstream returned 429".to_string())
        }
        Ok(response) if response.status().is_server_error() => {
            AttemptResult::RetryableFailure(format!("HTTP {}", response.status()))
        }
        Ok(response) if !response.status().is_success() => {
            AttemptResult::PermanentFailure(format!("HTTP {}", response.status()))
        }
        Ok(response) => match response.json::<serde_json::Value>().await {
            Ok(raw_payload) => {
                match serde_json::from_value::<PlayerResponse>(raw_payload.clone()) {
                    Ok(player) => AttemptResult::Success {
                        player,
                        raw_payload,
                    },
                    Err(e) => AttemptResult::RetryableFailure(format!(
                        "failed to parse player payload: {e}"
                    )),
                }
            }
            Err(e) => AttemptResult::RetryableFailure(format!("failed to parse JSON body: {e}")),
        },
        Err(e) => AttemptResult::RetryableFailure(format!("request failed: {e}")),
    };

    PlayerAttemptOutcome {
        username,
        attempt_number,
        result,
    }
}

async fn load_full_sweep_targets(
    client: &reqwest::Client,
    db: &PgPool,
) -> Result<FullSweepTargets> {
    let guild_url = format!("{WYNNCRAFT_API}/guild/{DEFAULT_GUILD_NAME}?identifier=username");

    match fetch_json_with_retry::<serde_json::Value>(client, &guild_url, 3).await {
        Ok(Some(guild_value)) => {
            let members = extract_member_names_from_value(&guild_value);
            if !members.is_empty() {
                return Ok(FullSweepTargets {
                    members,
                    used_fallback_roster: false,
                });
            }

            tracing::warn!(
                "Guild payload was empty when preparing full sweep; falling back to snapshot"
            );
        }
        Ok(None) => {
            tracing::warn!("Guild endpoint unavailable for full sweep; falling back to snapshot");
        }
        Err(e) => {
            tracing::warn!("Guild endpoint error for full sweep; falling back to snapshot: {e}");
        }
    }

    let snapshot = latest_guild_snapshot(db)
        .await?
        .ok_or_else(|| anyhow!("no guild snapshot available for fallback full sweep"))?;

    let members = extract_member_names_from_value(&snapshot);
    if members.is_empty() {
        return Err(anyhow!(
            "latest guild snapshot had no members; cannot execute full sweep"
        ));
    }

    Ok(FullSweepTargets {
        members,
        used_fallback_roster: true,
    })
}

async fn latest_guild_snapshot(db: &PgPool) -> Result<Option<serde_json::Value>> {
    let snapshot = sqlx::query_scalar::<_, serde_json::Value>(
        r#"
        SELECT guild_data
        FROM guild_snapshot
        ORDER BY updated_at DESC
        LIMIT 1
        "#,
    )
    .fetch_optional(db)
    .await
    .context("failed to query latest guild snapshot")?;

    Ok(snapshot)
}

async fn load_latest_snapshot_members(db: &PgPool) -> Result<Vec<String>> {
    let snapshot = latest_guild_snapshot(db).await?;
    Ok(snapshot
        .as_ref()
        .map(extract_member_names_from_value)
        .unwrap_or_default())
}

fn collect_member_names_from_parsed(members: &GuildMembers) -> Vec<String> {
    let mut usernames = Vec::new();
    usernames.extend(members.owner.keys().cloned());
    usernames.extend(members.chief.keys().cloned());
    usernames.extend(members.strategist.keys().cloned());
    usernames.extend(members.captain.keys().cloned());
    usernames.extend(members.recruiter.keys().cloned());
    usernames.extend(members.recruit.keys().cloned());
    normalize_usernames(usernames)
}

fn extract_member_names_from_value(value: &serde_json::Value) -> Vec<String> {
    let mut usernames = Vec::new();

    let Some(members) = value.get("members").and_then(|v| v.as_object()) else {
        return usernames;
    };

    for rank in [
        "owner",
        "chief",
        "strategist",
        "captain",
        "recruiter",
        "recruit",
    ] {
        if let Some(entries) = members.get(rank).and_then(|v| v.as_object()) {
            usernames.extend(entries.keys().cloned());
        }
    }

    normalize_usernames(usernames)
}

fn normalize_usernames(usernames: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();

    for username in usernames {
        let trimmed = username.trim();
        if trimmed.is_empty() {
            continue;
        }

        let key = trimmed.to_lowercase();
        if seen.insert(key) {
            out.push(trimmed.to_string());
        }
    }

    out.sort_by_cached_key(|name| name.to_lowercase());
    out
}

fn diff_new_members(previous: &[String], current: &[String]) -> Vec<String> {
    let previous_set = previous
        .iter()
        .map(|name| name.to_lowercase())
        .collect::<HashSet<_>>();

    current
        .iter()
        .filter(|name| !previous_set.contains(&name.to_lowercase()))
        .cloned()
        .collect()
}

async fn enqueue_sweep_job(
    sweep_tx: &mpsc::Sender<SweepJob>,
    job: SweepJob,
    counters: &Arc<QueueCounters>,
    status: &ScrapeStatusStore,
) -> Result<()> {
    counters.queued_jobs.fetch_add(1, Ordering::SeqCst);
    if matches!(job.kind, SweepKind::Incremental) {
        counters
            .queued_members
            .fetch_add(job.members.len(), Ordering::SeqCst);
    }

    let member_count = job.members.len();

    if let Err(e) = sweep_tx.send(job).await {
        decrement_atomic(&counters.queued_jobs, 1);
        if member_count > 0 {
            decrement_atomic(&counters.queued_members, member_count);
        }
        sync_queue_status(status, counters).await;
        return Err(anyhow!("failed to enqueue sweep job: {e}"));
    }

    sync_queue_status(status, counters).await;
    Ok(())
}

async fn sync_queue_status(status: &ScrapeStatusStore, counters: &Arc<QueueCounters>) {
    let active = counters.active.load(Ordering::SeqCst);
    let queued_jobs = counters.queued_jobs.load(Ordering::SeqCst);
    let queued_members = counters.queued_members.load(Ordering::SeqCst);

    status
        .update(|snapshot| {
            snapshot.player.active = active;
            snapshot.player.queued_jobs = queued_jobs;
            snapshot.player.queued_members = queued_members;
        })
        .await;
}

fn decrement_atomic(counter: &AtomicUsize, amount: usize) {
    if amount == 0 {
        return;
    }

    let mut current = counter.load(Ordering::SeqCst);
    loop {
        let next = current.saturating_sub(amount);
        match counter.compare_exchange(current, next, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => return,
            Err(actual) => current = actual,
        }
    }
}

async fn fetch_raid_completions(client: &reqwest::Client, guild_uuid: &str) -> Result<Option<u64>> {
    let mut total = 0u64;
    let mut had_successful_response = false;

    for lb in RAID_LEADERBOARDS {
        let url = format!("{WYNNCRAFT_API}/leaderboards/{lb}?resultLimit=1000");
        match fetch_json_with_retry::<HashMap<String, serde_json::Value>>(client, &url, 3).await {
            Ok(Some(entries)) => {
                had_successful_response = true;
                for entry in entries.values() {
                    if entry["uuid"].as_str() == Some(guild_uuid) {
                        total += entry["metadata"]["completions"].as_u64().unwrap_or(0);
                        break;
                    }
                }
            }
            Ok(None) => {
                tracing::warn!("Leaderboard {lb} unavailable (non-success response)");
            }
            Err(e) => {
                tracing::warn!("Leaderboard {lb} request failed: {e}");
            }
        }
    }

    if had_successful_response {
        Ok(Some(total))
    } else {
        Ok(None)
    }
}

async fn store_guild_snapshot(db: &PgPool, guild_data: &serde_json::Value) -> Result<()> {
    sqlx::query(
        r#"
        INSERT INTO guild_snapshot (guild_data, updated_at)
        VALUES ($1, now())
        "#,
    )
    .bind(guild_data)
    .execute(db)
    .await
    .context("failed to insert guild snapshot")?;

    Ok(())
}

async fn store_guild_metrics(db: &PgPool, raid_completions: u64) -> Result<()> {
    sqlx::query(
        r#"
        INSERT INTO guild_metrics (raid_completions, updated_at)
        VALUES ($1, now())
        "#,
    )
    .bind(raid_completions as i64)
    .execute(db)
    .await
    .context("failed to insert guild metrics")?;

    Ok(())
}

async fn upsert_player(
    db: &PgPool,
    username: &str,
    player: &PlayerResponse,
    raw_payload: &serde_json::Value,
) -> Result<()> {
    let first_join = player
        .first_join
        .as_deref()
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&chrono::Utc));

    let last_join = player
        .last_join
        .as_deref()
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&chrono::Utc));

    let playtime = player.playtime.map(|p| p as f32);
    let mut tx = db
        .begin()
        .await
        .context("failed to begin player upsert transaction")?;

    sqlx::query(
        r#"
        INSERT INTO player_data (
            username,
            uuid,
            raw_payload,
            global_data,
            playtime,
            first_join,
            last_join,
            online,
            server,
            is_current_member,
            first_seen_at,
            last_seen_at,
            left_at,
            updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, true, now(), now(), NULL, now())
        ON CONFLICT (username) DO UPDATE SET
            uuid = EXCLUDED.uuid,
            raw_payload = EXCLUDED.raw_payload,
            global_data = EXCLUDED.global_data,
            playtime = EXCLUDED.playtime,
            first_join = EXCLUDED.first_join,
            last_join = EXCLUDED.last_join,
            online = EXCLUDED.online,
            server = EXCLUDED.server,
            is_current_member = true,
            first_seen_at = COALESCE(player_data.first_seen_at, EXCLUDED.first_seen_at),
            last_seen_at = now(),
            left_at = NULL,
            updated_at = now()
        "#,
    )
    .bind(username)
    .bind(&player.uuid)
    .bind(raw_payload)
    .bind(&player.global_data)
    .bind(playtime)
    .bind(first_join)
    .bind(last_join)
    .bind(player.online)
    .bind(&player.server)
    .execute(&mut *tx)
    .await
    .with_context(|| format!("failed to upsert player {username}"))?;

    sqlx::query(
        r#"
        INSERT INTO player_data_history (
            username,
            uuid,
            raw_payload,
            global_data,
            playtime,
            first_join,
            last_join,
            online,
            server,
            scraped_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, now())
        "#,
    )
    .bind(username)
    .bind(&player.uuid)
    .bind(raw_payload)
    .bind(&player.global_data)
    .bind(playtime)
    .bind(first_join)
    .bind(last_join)
    .bind(player.online)
    .bind(&player.server)
    .execute(&mut *tx)
    .await
    .with_context(|| format!("failed to insert player history for {username}"))?;

    tx.commit()
        .await
        .with_context(|| format!("failed to commit player transaction for {username}"))?;

    Ok(())
}

async fn mark_inactive_members(db: &PgPool, active_members: &[String]) -> Result<()> {
    if active_members.is_empty() {
        return Ok(());
    }

    sqlx::query(
        r#"
        UPDATE player_data
        SET
            is_current_member = false,
            left_at = COALESCE(left_at, now()),
            updated_at = now()
        WHERE is_current_member = true
          AND NOT (username = ANY($1))
        "#,
    )
    .bind(active_members)
    .execute(db)
    .await
    .context("failed to mark inactive members after full sweep")?;

    Ok(())
}

async fn fetch_json_with_retry<T: DeserializeOwned>(
    client: &reqwest::Client,
    url: &str,
    max_attempts: usize,
) -> Result<Option<T>> {
    let attempts = max_attempts.max(1);

    for _attempt in 1..=attempts {
        let response = client
            .get(url)
            .send()
            .await
            .with_context(|| format!("request failed for {url}"))?;

        if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            let delay = retry_after_delay(&response);
            tracing::warn!("HTTP 429 for {url}; backing off {}s", delay.as_secs());
            tokio::time::sleep(delay).await;
            continue;
        }

        if !response.status().is_success() {
            tracing::warn!("HTTP {} for {url}", response.status());
            return Ok(None);
        }

        let parsed = response
            .json::<T>()
            .await
            .with_context(|| format!("failed to parse JSON for {url}"))?;
        return Ok(Some(parsed));
    }

    Ok(None)
}

fn retry_after_delay(response: &reqwest::Response) -> Duration {
    let header_value = response
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok());
    parse_retry_after(header_value)
}

fn parse_retry_after(value: Option<&str>) -> Duration {
    value
        .and_then(|v| v.parse::<u64>().ok())
        .map(Duration::from_secs)
        .unwrap_or(Duration::from_secs(DEFAULT_RETRY_AFTER_SECS))
}

fn parse_timezone(raw: &str) -> Tz {
    Tz::from_str(raw).unwrap_or_else(|_| {
        tracing::warn!("Invalid SCRAPE_TIMEZONE '{raw}', falling back to Europe/Stockholm");
        chrono_tz::Europe::Stockholm
    })
}

fn next_interval_boundary(
    now_utc: DateTime<Utc>,
    timezone: Tz,
    interval_minutes: u32,
) -> DateTime<Utc> {
    let interval_minutes = interval_minutes.max(1) as i64;
    let now_local = now_utc.with_timezone(&timezone);

    let minute_of_day = (now_local.hour() as i64) * 60 + (now_local.minute() as i64);
    let mut next_minute_of_day = ((minute_of_day / interval_minutes) + 1) * interval_minutes;

    let mut target_date = now_local.date_naive();
    while next_minute_of_day >= 24 * 60 {
        next_minute_of_day -= 24 * 60;
        target_date += ChronoDuration::days(1);
    }

    let target_hour = (next_minute_of_day / 60) as u32;
    let target_minute = (next_minute_of_day % 60) as u32;

    let naive_local = target_date
        .and_hms_opt(target_hour, target_minute, 0)
        .expect("valid local run boundary");

    resolve_local_datetime(timezone, naive_local).with_timezone(&Utc)
}

fn next_daily_boundary(
    now_utc: DateTime<Utc>,
    timezone: Tz,
    hour_local: u32,
    minute_local: u32,
) -> DateTime<Utc> {
    let now_local = now_utc.with_timezone(&timezone);

    let mut target_date = now_local.date_naive();
    let target_today = target_date
        .and_hms_opt(hour_local.min(23), minute_local.min(59), 0)
        .expect("retention run time is valid");
    let target_today = resolve_local_datetime(timezone, target_today);

    if target_today <= now_local {
        target_date += ChronoDuration::days(1);
    }

    let naive_local = target_date
        .and_hms_opt(hour_local.min(23), minute_local.min(59), 0)
        .expect("retention run time is valid");

    resolve_local_datetime(timezone, naive_local).with_timezone(&Utc)
}

fn resolve_local_datetime(timezone: Tz, naive_local: NaiveDateTime) -> DateTime<Tz> {
    let mut candidate = naive_local;

    for _ in 0..180 {
        match timezone.from_local_datetime(&candidate) {
            LocalResult::Single(dt) => return dt,
            LocalResult::Ambiguous(dt, _) => return dt,
            LocalResult::None => {
                candidate += ChronoDuration::minutes(1);
            }
        }
    }

    timezone.from_utc_datetime(&Utc::now().naive_utc())
}

async fn sleep_until_utc(target: DateTime<Utc>) {
    let now = Utc::now();
    let wait = target - now;

    if let Ok(duration) = wait.to_std() {
        if !duration.is_zero() {
            tokio::time::sleep(duration).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        diff_new_members, extract_member_names_from_value, next_daily_boundary,
        next_interval_boundary,
    };
    use chrono::{TimeZone, Timelike};

    #[test]
    fn next_interval_boundary_aligns_to_quarter_hour_in_stockholm() {
        let timezone = chrono_tz::Europe::Stockholm;
        let now = chrono::Utc.with_ymd_and_hms(2026, 3, 3, 12, 7, 10).unwrap();

        let next = next_interval_boundary(now, timezone, 15);
        let local_next = next.with_timezone(&timezone);

        assert_eq!(local_next.minute(), 15);
        assert_eq!(local_next.second(), 0);
    }

    #[test]
    fn next_daily_boundary_moves_to_next_day_after_cutoff() {
        let timezone = chrono_tz::Europe::Stockholm;
        let now = chrono::Utc.with_ymd_and_hms(2026, 3, 3, 23, 30, 0).unwrap();

        let next = next_daily_boundary(now, timezone, 0, 5);
        let local_next = next.with_timezone(&timezone);

        assert_eq!(local_next.hour(), 0);
        assert_eq!(local_next.minute(), 5);
        assert!(local_next.date_naive() > now.with_timezone(&timezone).date_naive());
    }

    #[test]
    fn extract_member_names_reads_all_rank_buckets() {
        let guild = serde_json::json!({
            "members": {
                "owner": {"Alpha": {}},
                "chief": {"Bravo": {}},
                "strategist": {"Charlie": {}},
                "captain": {"Delta": {}},
                "recruiter": {"Echo": {}},
                "recruit": {"Foxtrot": {}}
            }
        });

        let members = extract_member_names_from_value(&guild);
        assert_eq!(members.len(), 6);
        assert!(members.iter().any(|m| m == "Alpha"));
        assert!(members.iter().any(|m| m == "Foxtrot"));
    }

    #[test]
    fn diff_new_members_returns_only_added() {
        let previous = vec!["Alpha".to_string(), "Bravo".to_string()];
        let current = vec!["Alpha".to_string(), "Charlie".to_string()];

        let added = diff_new_members(&previous, &current);
        assert_eq!(added, vec!["Charlie".to_string()]);
    }
}
