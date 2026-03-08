use std::collections::BTreeMap;
use std::io::Cursor;

use ab_glyph::{FontArc, PxScale};
use anyhow::{Context, Result};
use chrono::{DateTime, Duration, Utc};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use imageproc::drawing::{
    draw_filled_rect_mut, draw_hollow_rect_mut, draw_line_segment_mut, draw_text_mut, text_size,
};
use imageproc::rect::Rect;
use sqlx::PgPool;

const WIDTH: u32 = 1200;
const HEADER_HEIGHT: i32 = 142;
const PANEL_GAP: i32 = 24;
const PANEL_HEIGHT: i32 = 320;
const CANVAS_BOTTOM_PAD: i32 = 24;
const PLOT_LEFT_PAD: i32 = 96;
const PLOT_RIGHT_PAD: i32 = 28;
const PLOT_TOP_PAD: i32 = 78;
const PLOT_BOTTOM_PAD: i32 = 42;
const CHART_BUCKET_HOURS: i64 = 6;
pub const PLAYER_STATS_PAGE_COUNT: usize = 4;

const FONT_REGULAR: &[u8] = include_bytes!("../../public/fonts/minecraft-regular.otf");
const FONT_BOLD: &[u8] = include_bytes!("../../public/fonts/minecraft-bold.otf");

const BG: Rgba<u8> = Rgba([12, 14, 23, 255]);
const PANEL_BG: Rgba<u8> = Rgba([19, 22, 31, 255]);
const PLOT_BG: Rgba<u8> = Rgba([26, 29, 42, 255]);
const PANEL_BORDER: Rgba<u8> = Rgba([40, 44, 62, 255]);
const GRID: Rgba<u8> = Rgba([40, 44, 62, 255]);
const AXIS: Rgba<u8> = Rgba([58, 63, 92, 255]);
const TEXT_PRIMARY: Rgba<u8> = Rgba([226, 224, 216, 255]);
const TEXT_MUTED: Rgba<u8> = Rgba([154, 149, 144, 255]);
const GOLD_LIGHT: Rgba<u8> = Rgba([255, 217, 102, 255]);
const GOLD: Rgba<u8> = Rgba([245, 197, 66, 255]);
const GOLD_DARK: Rgba<u8> = Rgba([196, 154, 42, 255]);
const SHADOW: Rgba<u8> = Rgba([9, 10, 16, 255]);
const RAID_LINE: Rgba<u8> = GOLD_LIGHT;
const WAR_LINE: Rgba<u8> = GOLD_DARK;
const JOIN_MARKER: Rgba<u8> = GOLD;

#[derive(Clone, Copy)]
enum FontWeight {
    Regular,
    Bold,
}

#[derive(Clone, Copy)]
enum TextAlign {
    Left,
    Center,
    Right,
}

struct ChartFonts {
    regular: FontArc,
    bold: FontArc,
}

impl ChartFonts {
    fn load() -> Result<Self> {
        Ok(Self {
            regular: FontArc::try_from_slice(FONT_REGULAR)
                .context("failed to parse regular Minecraft font")?,
            bold: FontArc::try_from_slice(FONT_BOLD)
                .context("failed to parse bold Minecraft font")?,
        })
    }

    fn font(&self, weight: FontWeight) -> &FontArc {
        match weight {
            FontWeight::Regular => &self.regular,
            FontWeight::Bold => &self.bold,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ActivityReport {
    pub display_name: String,
    pub recruit_since: DateTime<Utc>,
    pub generated_at: DateTime<Utc>,
    pub latest_scraped_at: Option<DateTime<Utc>>,
    pub raids: MetricReport,
    pub wars: MetricReport,
}

impl ActivityReport {
    pub fn has_any_chart_data(&self) -> bool {
        self.raids.has_chart_data() || self.wars.has_chart_data()
    }

    pub fn summary_text(&self) -> String {
        let latest_scrape = self.latest_scraped_at.unwrap_or(self.generated_at);
        format!(
            "Activity since recruit join for `{}`\nJoined: <t:{}:F>\nGuild raids since join: {}\nWars since join: {}\nLatest scrape: <t:{}:R>",
            self.display_name,
            self.recruit_since.timestamp(),
            format_metric_value(self.raids.since_join_total),
            format_metric_value(self.wars.since_join_total),
            latest_scrape.timestamp(),
        )
    }

    pub fn unavailable_text(&self) -> String {
        format!(
            "Activity since recruit join is unavailable for `{}` right now.\nReason: no matched Wynn history with usable raid/war totals was found after this recruit cycle started.",
            self.display_name
        )
    }
}

#[derive(Clone, Debug)]
pub struct MetricReport {
    pub title: &'static str,
    pub current_total: Option<i64>,
    pub since_join_total: Option<i64>,
    pub points: Vec<MetricPoint>,
}

impl MetricReport {
    fn has_chart_data(&self) -> bool {
        self.points.len() > 1
    }

    fn start_total(&self) -> Option<i64> {
        match (self.current_total, self.since_join_total) {
            (Some(current_total), Some(delta)) => Some((current_total - delta).max(0)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MetricPoint {
    pub timestamp: DateTime<Utc>,
    pub value: i64,
}

#[derive(sqlx::FromRow)]
struct HistoryRow {
    scraped_at: DateTime<Utc>,
    guild_raid_total: Option<i64>,
    wars_total: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerStatsPage {
    GuildActivity,
    Progression,
    Collection,
    Completions,
}

impl PlayerStatsPage {
    pub fn from_page_number(page: usize) -> Option<Self> {
        match page {
            1 => Some(Self::GuildActivity),
            2 => Some(Self::Progression),
            3 => Some(Self::Collection),
            4 => Some(Self::Completions),
            _ => None,
        }
    }

    pub fn page_number(self) -> usize {
        match self {
            Self::GuildActivity => 1,
            Self::Progression => 2,
            Self::Collection => 3,
            Self::Completions => 4,
        }
    }

    pub fn total_pages(self) -> usize {
        PLAYER_STATS_PAGE_COUNT
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::GuildActivity => "Guild Activity",
            Self::Progression => "Progression",
            Self::Collection => "Collection",
            Self::Completions => "PvE Completions",
        }
    }

    fn metrics(self) -> [PlayerStatsMetricKind; 2] {
        match self {
            Self::GuildActivity => [PlayerStatsMetricKind::GuildRaids, PlayerStatsMetricKind::Wars],
            Self::Progression => [
                PlayerStatsMetricKind::TotalLevel,
                PlayerStatsMetricKind::QuestsCompleted,
            ],
            Self::Collection => [
                PlayerStatsMetricKind::MobsKilled,
                PlayerStatsMetricKind::ChestsFound,
            ],
            Self::Completions => [
                PlayerStatsMetricKind::RaidsCompleted,
                PlayerStatsMetricKind::DungeonsCompleted,
            ],
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum PlayerStatsMetricKind {
    GuildRaids,
    Wars,
    TotalLevel,
    QuestsCompleted,
    MobsKilled,
    ChestsFound,
    RaidsCompleted,
    DungeonsCompleted,
}

impl PlayerStatsMetricKind {
    fn title(self) -> &'static str {
        match self {
            Self::GuildRaids => "Guild Raids",
            Self::Wars => "Wars",
            Self::TotalLevel => "Total Level",
            Self::QuestsCompleted => "Quests Completed",
            Self::MobsKilled => "Mobs Killed",
            Self::ChestsFound => "Chests Found",
            Self::RaidsCompleted => "Raids Completed",
            Self::DungeonsCompleted => "Dungeons Completed",
        }
    }

    fn color(self) -> Rgba<u8> {
        match self {
            Self::GuildRaids | Self::TotalLevel | Self::MobsKilled | Self::RaidsCompleted => {
                GOLD_LIGHT
            }
            Self::Wars | Self::QuestsCompleted | Self::ChestsFound | Self::DungeonsCompleted => {
                GOLD_DARK
            }
        }
    }

    fn select(self, row: &PlayerStatsHistoryRow) -> Option<i64> {
        match self {
            Self::GuildRaids => row.guild_raid_total,
            Self::Wars => row.wars_total,
            Self::TotalLevel => row.total_level,
            Self::QuestsCompleted => row.quests_completed,
            Self::MobsKilled => row.mobs_killed,
            Self::ChestsFound => row.chests_found,
            Self::RaidsCompleted => row.raids_total,
            Self::DungeonsCompleted => row.dungeons_total,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PlayerStatsPageReport {
    pub display_name: String,
    pub generated_at: DateTime<Utc>,
    pub latest_scraped_at: Option<DateTime<Utc>>,
    pub page: PlayerStatsPage,
    unavailable_reason: PlayerStatsUnavailableReason,
    metrics: Vec<StatsMetricReport>,
}

impl PlayerStatsPageReport {
    pub fn page_number(&self) -> usize {
        self.page.page_number()
    }

    pub fn total_pages(&self) -> usize {
        self.page.total_pages()
    }

    pub fn has_any_chart_data(&self) -> bool {
        self.metrics.iter().any(StatsMetricReport::has_chart_data)
    }

    pub fn summary_text(&self) -> String {
        let latest_scrape = self.latest_scraped_at.unwrap_or(self.generated_at);
        format!(
            "Player stats history for `{}`\nPage: {}/{} ({})\nLatest scrape: <t:{}:R>\nUse the buttons below to switch pages.",
            self.display_name,
            self.page_number(),
            self.total_pages(),
            self.page.title(),
            latest_scrape.timestamp(),
        )
    }

    pub fn unavailable_text(&self) -> String {
        let reason = match self.unavailable_reason {
            PlayerStatsUnavailableReason::TrackedPlayerMissing => {
                "this player has not been scraped by the backend yet."
            }
            PlayerStatsUnavailableReason::NoSnapshotHistory => {
                "the backend knows this player, but there are no stored snapshots yet."
            }
            PlayerStatsUnavailableReason::NoUsablePageHistory => {
                "usable snapshots exist, but there is not enough tracked data for this page yet."
            }
        };

        format!(
            "Tracked player history is unavailable for `{}` right now.\nReason: {}",
            self.display_name, reason
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlayerStatsUnavailableReason {
    TrackedPlayerMissing,
    NoSnapshotHistory,
    NoUsablePageHistory,
}

#[derive(Clone, Debug)]
struct StatsMetricReport {
    title: &'static str,
    current_total: Option<i64>,
    change_total: Option<i64>,
    points: Vec<MetricPoint>,
    color: Rgba<u8>,
}

impl StatsMetricReport {
    fn has_chart_data(&self) -> bool {
        self.points.len() > 1
    }

    fn start_total(&self) -> Option<i64> {
        self.points
            .first()
            .map(|point| point.value)
            .or_else(|| match (self.current_total, self.change_total) {
                (Some(current_total), Some(delta)) => Some((current_total - delta).max(0)),
                _ => None,
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AxisWindow {
    min: i64,
    max: i64,
}

impl AxisWindow {
    fn span(self) -> i64 {
        (self.max - self.min).max(1)
    }
}

#[derive(sqlx::FromRow)]
struct PlayerStatsHistoryRow {
    scraped_at: DateTime<Utc>,
    guild_raid_total: Option<i64>,
    wars_total: Option<i64>,
    total_level: Option<i64>,
    mobs_killed: Option<i64>,
    chests_found: Option<i64>,
    dungeons_total: Option<i64>,
    raids_total: Option<i64>,
    quests_completed: Option<i64>,
}

async fn table_exists(db: &PgPool, table_name: &str) -> bool {
    sqlx::query_scalar("SELECT COALESCE(to_regclass($1) IS NOT NULL, false)")
        .bind(table_name)
        .fetch_one(db)
        .await
        .unwrap_or(false)
}

async fn backend_activity_schema_available(db: &PgPool) -> bool {
    table_exists(db, "public.players").await
        && table_exists(db, "public.player_snapshots").await
        && table_exists(db, "public.global_data").await
}

async fn backend_graid_breakdown_available(db: &PgPool) -> bool {
    table_exists(db, "public.player_snapshot_guild_raids").await
}

pub async fn build_activity_report(
    db: &PgPool,
    username: &str,
    display_name: &str,
    recruit_since: DateTime<Utc>,
    generated_at: DateTime<Utc>,
) -> Result<ActivityReport> {
    if backend_activity_schema_available(db).await {
        let rows = fetch_backend_activity_history(db, username, generated_at).await?;
        let latest_scraped_at = rows.last().map(|row| row.scraped_at);

        return Ok(ActivityReport {
            display_name: sanitize_label(display_name),
            recruit_since,
            generated_at,
            latest_scraped_at,
            raids: build_metric_report(
                "Guild Raids Since Join",
                recruit_since,
                generated_at,
                &rows,
                |row| row.guild_raid_total,
            ),
            wars: build_metric_report(
                "Wars Since Join",
                recruit_since,
                generated_at,
                &rows,
                |row| row.wars_total,
            ),
        });
    }

    let raid_rows = fetch_guild_raid_history(db, username, generated_at).await?;
    let war_rows: Vec<HistoryRow> = if table_exists(db, "public.player_data_history").await {
        sqlx::query_as(
            r#"
            SELECT scraped_at,
                   NULL::bigint AS guild_raid_total,
                   CASE
                       WHEN jsonb_typeof(global_data->'wars') = 'number'
                           THEN (global_data->>'wars')::bigint
                       ELSE NULL
                   END AS wars_total
            FROM player_data_history
            WHERE lower(username) = lower($1)
              AND scraped_at <= $2
            ORDER BY scraped_at ASC
            "#,
        )
        .bind(username)
        .bind(generated_at)
        .fetch_all(db)
        .await
        .with_context(|| format!("failed to fetch player_data_history for {username}"))?
    } else {
        Vec::new()
    };

    let latest_scraped_at = raid_rows
        .last()
        .map(|row| row.scraped_at)
        .into_iter()
        .chain(war_rows.last().map(|row| row.scraped_at))
        .max();

    Ok(ActivityReport {
        display_name: sanitize_label(display_name),
        recruit_since,
        generated_at,
        latest_scraped_at,
        raids: build_metric_report(
            "Guild Raids Since Join",
            recruit_since,
            generated_at,
            &raid_rows,
            |row| row.guild_raid_total,
        ),
        wars: build_metric_report(
            "Wars Since Join",
            recruit_since,
            generated_at,
            &war_rows,
            |row| row.wars_total,
        ),
    })
}

pub async fn build_player_stats_page_report(
    db: &PgPool,
    username: &str,
    display_name: &str,
    generated_at: DateTime<Utc>,
    page: PlayerStatsPage,
) -> Result<PlayerStatsPageReport> {
    let rows = fetch_player_stats_history(db, username, generated_at).await?;
    let latest_scraped_at = rows.last().map(|row| row.scraped_at);

    let metrics = page
        .metrics()
        .into_iter()
        .map(|metric| build_stats_metric_report(metric, &rows, generated_at))
        .collect();

    let unavailable_reason = if rows.is_empty() {
        if backend_activity_schema_available(db).await {
            if backend_player_exists(db, username).await? {
                PlayerStatsUnavailableReason::NoSnapshotHistory
            } else {
                PlayerStatsUnavailableReason::TrackedPlayerMissing
            }
        } else {
            PlayerStatsUnavailableReason::NoSnapshotHistory
        }
    } else {
        PlayerStatsUnavailableReason::NoUsablePageHistory
    };

    Ok(PlayerStatsPageReport {
        display_name: sanitize_label(display_name),
        generated_at,
        latest_scraped_at,
        page,
        unavailable_reason,
        metrics,
    })
}

async fn backend_player_exists(db: &PgPool, username: &str) -> Result<bool> {
    sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS(
            SELECT 1
            FROM players
            WHERE lower(username) = lower($1)
        )
        "#,
    )
    .bind(username)
    .fetch_one(db)
    .await
    .with_context(|| format!("failed to check backend player existence for {username}"))
}

async fn fetch_backend_activity_history(
    db: &PgPool,
    username: &str,
    generated_at: DateTime<Utc>,
) -> Result<Vec<HistoryRow>> {
    let query = if backend_graid_breakdown_available(db).await {
        r#"
        SELECT ps.created_at AS scraped_at,
               COALESCE(SUM(psgr.total_count)::bigint, gd.guild_raids::bigint) AS guild_raid_total,
               gd.wars::bigint AS wars_total
        FROM players p
        JOIN player_snapshots ps
          ON ps.player_uuid = p.uuid
        LEFT JOIN global_data gd
          ON gd.player_snapshot_id = ps.id
        LEFT JOIN player_snapshot_guild_raids psgr
          ON psgr.player_snapshot_id = ps.id
        WHERE lower(p.username) = lower($1)
          AND ps.created_at <= $2
        GROUP BY ps.id, ps.created_at, gd.guild_raids, gd.wars
        ORDER BY ps.created_at ASC, ps.id ASC
        "#
    } else {
        r#"
        SELECT ps.created_at AS scraped_at,
               gd.guild_raids::bigint AS guild_raid_total,
               gd.wars::bigint AS wars_total
        FROM players p
        JOIN player_snapshots ps
          ON ps.player_uuid = p.uuid
        LEFT JOIN global_data gd
          ON gd.player_snapshot_id = ps.id
        WHERE lower(p.username) = lower($1)
          AND ps.created_at <= $2
        ORDER BY ps.created_at ASC, ps.id ASC
        "#
    };

    sqlx::query_as(query)
        .bind(username)
        .bind(generated_at)
        .fetch_all(db)
        .await
        .with_context(|| format!("failed to fetch backend activity history for {username}"))
}

async fn fetch_guild_raid_history(
    db: &PgPool,
    username: &str,
    generated_at: DateTime<Utc>,
) -> Result<Vec<HistoryRow>> {
    let snapshot_rows: Vec<HistoryRow> = if table_exists(db, "public.guild_snapshot").await {
        sqlx::query_as(
            r#"
            SELECT updated_at AS scraped_at,
                   COALESCE(
                       NULLIF(guild_data #>> ARRAY['members', 'owner', $1, 'guildRaids', 'total'], '')::bigint,
                       NULLIF(guild_data #>> ARRAY['members', 'chief', $1, 'guildRaids', 'total'], '')::bigint,
                       NULLIF(guild_data #>> ARRAY['members', 'strategist', $1, 'guildRaids', 'total'], '')::bigint,
                       NULLIF(guild_data #>> ARRAY['members', 'captain', $1, 'guildRaids', 'total'], '')::bigint,
                       NULLIF(guild_data #>> ARRAY['members', 'recruiter', $1, 'guildRaids', 'total'], '')::bigint,
                       NULLIF(guild_data #>> ARRAY['members', 'recruit', $1, 'guildRaids', 'total'], '')::bigint
                   ) AS guild_raid_total,
                   NULL::bigint AS wars_total
            FROM guild_snapshot
            WHERE updated_at <= $2
              AND (
                  guild_data #> ARRAY['members', 'owner', $1] IS NOT NULL
                  OR guild_data #> ARRAY['members', 'chief', $1] IS NOT NULL
                  OR guild_data #> ARRAY['members', 'strategist', $1] IS NOT NULL
                  OR guild_data #> ARRAY['members', 'captain', $1] IS NOT NULL
                  OR guild_data #> ARRAY['members', 'recruiter', $1] IS NOT NULL
                  OR guild_data #> ARRAY['members', 'recruit', $1] IS NOT NULL
              )
            ORDER BY updated_at ASC
            "#,
        )
        .bind(username)
        .bind(generated_at)
        .fetch_all(db)
        .await
        .with_context(|| format!("failed to fetch guild_snapshot history for {username}"))?
    } else {
        Vec::new()
    };

    if !snapshot_rows.is_empty() {
        return Ok(snapshot_rows);
    }

    if !table_exists(db, "public.player_data_history").await {
        return Ok(Vec::new());
    }

    let player_rows = sqlx::query_as(
        r#"
        SELECT scraped_at,
               CASE
                   WHEN jsonb_typeof(global_data->'guildRaids'->'total') = 'number'
                       THEN (global_data->'guildRaids'->>'total')::bigint
                   ELSE NULL
               END AS guild_raid_total,
               NULL::bigint AS wars_total
        FROM player_data_history
        WHERE lower(username) = lower($1)
          AND scraped_at <= $2
        ORDER BY scraped_at ASC
        "#,
    )
    .bind(username)
    .bind(generated_at)
    .fetch_all(db)
    .await
    .with_context(|| {
        format!("failed to fetch fallback player_data_history guildRaids for {username}")
    })?;

    Ok(player_rows)
}

async fn fetch_player_stats_history(
    db: &PgPool,
    username: &str,
    generated_at: DateTime<Utc>,
) -> Result<Vec<PlayerStatsHistoryRow>> {
    if backend_activity_schema_available(db).await {
        let query = if backend_graid_breakdown_available(db).await {
            r#"
            SELECT ps.created_at AS scraped_at,
                   COALESCE(SUM(psgr.total_count)::bigint, gd.guild_raids::bigint) AS guild_raid_total,
                   gd.wars::bigint AS wars_total,
                   gd.total_level::bigint AS total_level,
                   gd.mobs_killed::bigint AS mobs_killed,
                   gd.chests_found::bigint AS chests_found,
                   gd.dungeons_total::bigint AS dungeons_total,
                   gd.raids_total::bigint AS raids_total,
                   gd.completed_quests::bigint AS quests_completed
            FROM players p
            JOIN player_snapshots ps
              ON ps.player_uuid = p.uuid
            LEFT JOIN global_data gd
              ON gd.player_snapshot_id = ps.id
            LEFT JOIN player_snapshot_guild_raids psgr
              ON psgr.player_snapshot_id = ps.id
            WHERE lower(p.username) = lower($1)
              AND ps.created_at <= $2
            GROUP BY ps.id,
                     ps.created_at,
                     gd.guild_raids,
                     gd.wars,
                     gd.total_level,
                     gd.mobs_killed,
                     gd.chests_found,
                     gd.dungeons_total,
                     gd.raids_total,
                     gd.completed_quests
            ORDER BY ps.created_at ASC, ps.id ASC
            "#
        } else {
            r#"
            SELECT ps.created_at AS scraped_at,
                   gd.guild_raids::bigint AS guild_raid_total,
                   gd.wars::bigint AS wars_total,
                   gd.total_level::bigint AS total_level,
                   gd.mobs_killed::bigint AS mobs_killed,
                   gd.chests_found::bigint AS chests_found,
                   gd.dungeons_total::bigint AS dungeons_total,
                   gd.raids_total::bigint AS raids_total,
                   gd.completed_quests::bigint AS quests_completed
            FROM players p
            JOIN player_snapshots ps
              ON ps.player_uuid = p.uuid
            LEFT JOIN global_data gd
              ON gd.player_snapshot_id = ps.id
            WHERE lower(p.username) = lower($1)
              AND ps.created_at <= $2
            ORDER BY ps.created_at ASC, ps.id ASC
            "#
        };

        return sqlx::query_as(query)
            .bind(username)
            .bind(generated_at)
            .fetch_all(db)
            .await
            .with_context(|| format!("failed to fetch player stats history for {username}"));
    }

    if !table_exists(db, "public.player_data_history").await {
        return Ok(Vec::new());
    }

    sqlx::query_as(
        r#"
        SELECT scraped_at,
               CASE
                   WHEN jsonb_typeof(global_data->'guildRaids'->'total') = 'number'
                       THEN (global_data->'guildRaids'->>'total')::bigint
                   ELSE NULL
               END AS guild_raid_total,
               CASE
                   WHEN jsonb_typeof(global_data->'wars') = 'number'
                       THEN (global_data->>'wars')::bigint
                   ELSE NULL
               END AS wars_total,
               CASE
                   WHEN jsonb_typeof(global_data->'totalLevel') = 'number'
                       THEN (global_data->>'totalLevel')::bigint
                   WHEN jsonb_typeof(global_data->'total_level') = 'number'
                       THEN (global_data->>'total_level')::bigint
                   ELSE NULL
               END AS total_level,
               CASE
                   WHEN jsonb_typeof(global_data->'mobsKilled') = 'number'
                       THEN (global_data->>'mobsKilled')::bigint
                   WHEN jsonb_typeof(global_data->'mobs_killed') = 'number'
                       THEN (global_data->>'mobs_killed')::bigint
                   WHEN jsonb_typeof(global_data->'killedMobs') = 'number'
                       THEN (global_data->>'killedMobs')::bigint
                   ELSE NULL
               END AS mobs_killed,
               CASE
                   WHEN jsonb_typeof(global_data->'chestsFound') = 'number'
                       THEN (global_data->>'chestsFound')::bigint
                   WHEN jsonb_typeof(global_data->'chests_found') = 'number'
                       THEN (global_data->>'chests_found')::bigint
                   ELSE NULL
               END AS chests_found,
               CASE
                   WHEN jsonb_typeof(global_data->'dungeons'->'total') = 'number'
                       THEN (global_data->'dungeons'->>'total')::bigint
                   ELSE NULL
               END AS dungeons_total,
               CASE
                   WHEN jsonb_typeof(global_data->'raids'->'total') = 'number'
                       THEN (global_data->'raids'->>'total')::bigint
                   ELSE NULL
               END AS raids_total,
               CASE
                   WHEN jsonb_typeof(global_data->'quests') = 'number'
                       THEN (global_data->>'quests')::bigint
                   WHEN jsonb_typeof(global_data->'completedQuests') = 'number'
                       THEN (global_data->>'completedQuests')::bigint
                   ELSE NULL
               END AS quests_completed
        FROM player_data_history
        WHERE lower(username) = lower($1)
          AND scraped_at <= $2
        ORDER BY scraped_at ASC
        "#,
    )
    .bind(username)
    .bind(generated_at)
    .fetch_all(db)
    .await
    .with_context(|| format!("failed to fetch fallback player stats history for {username}"))
}

fn build_stats_metric_report(
    metric: PlayerStatsMetricKind,
    rows: &[PlayerStatsHistoryRow],
    generated_at: DateTime<Utc>,
) -> StatsMetricReport {
    let first = rows
        .iter()
        .find_map(|row| metric.select(row).map(|value| (row.scraped_at, value)));
    let current_total = rows.iter().filter_map(|row| metric.select(row)).next_back();

    let (Some((start_at, start_total)), Some(current_total)) = (first, current_total) else {
        return StatsMetricReport {
            title: metric.title(),
            current_total,
            change_total: None,
            points: Vec::new(),
            color: metric.color(),
        };
    };

    StatsMetricReport {
        title: metric.title(),
        current_total: Some(current_total),
        change_total: Some((current_total - start_total).max(0)),
        points: bucket_absolute_points(rows, start_at, generated_at, |row| metric.select(row)),
        color: metric.color(),
    }
}

fn bucket_absolute_points<F>(
    rows: &[PlayerStatsHistoryRow],
    start_at: DateTime<Utc>,
    generated_at: DateTime<Utc>,
    metric: F,
) -> Vec<MetricPoint>
where
    F: Fn(&PlayerStatsHistoryRow) -> Option<i64>,
{
    let start_total = rows
        .iter()
        .find_map(|row| (row.scraped_at >= start_at).then(|| metric(row)).flatten())
        .unwrap_or(0);

    let mut bucket_values = BTreeMap::new();
    bucket_values.insert(start_at, start_total);

    for row in rows.iter().filter(|row| row.scraped_at >= start_at) {
        let Some(total) = metric(row) else {
            continue;
        };
        let bucket = bucket_start(start_at, row.scraped_at);
        bucket_values
            .entry(bucket)
            .and_modify(|value| *value = (*value).max(total))
            .or_insert(total);
    }

    let mut points = vec![MetricPoint {
        timestamp: start_at,
        value: start_total,
    }];
    let mut last_value = start_total;
    let final_bucket = bucket_start(start_at, generated_at);
    let mut cursor = start_at + Duration::hours(CHART_BUCKET_HOURS);

    while cursor <= final_bucket {
        let previous_bucket = cursor - Duration::hours(CHART_BUCKET_HOURS);
        if let Some(value) = bucket_values.get(&previous_bucket) {
            last_value = last_value.max(*value);
        }
        points.push(MetricPoint {
            timestamp: cursor,
            value: last_value,
        });
        cursor += Duration::hours(CHART_BUCKET_HOURS);
    }

    if let Some(value) = bucket_values.get(&final_bucket) {
        last_value = last_value.max(*value);
    }

    if points.last().map(|point| point.timestamp) != Some(generated_at) {
        points.push(MetricPoint {
            timestamp: generated_at,
            value: last_value,
        });
    }

    points
}

fn build_metric_report<F>(
    title: &'static str,
    recruit_since: DateTime<Utc>,
    generated_at: DateTime<Utc>,
    rows: &[HistoryRow],
    metric: F,
) -> MetricReport
where
    F: Fn(&HistoryRow) -> Option<i64>,
{
    let baseline = select_baseline(rows, recruit_since, &metric);
    let current_total = rows.iter().filter_map(&metric).next_back();

    let (Some((_, baseline_total)), Some(current_total)) = (baseline, current_total) else {
        return MetricReport {
            title,
            current_total,
            since_join_total: None,
            points: Vec::new(),
        };
    };

    let since_join_total = Some((current_total - baseline_total).max(0));
    let points =
        bucket_cumulative_points(rows, recruit_since, generated_at, baseline_total, metric);

    MetricReport {
        title,
        current_total: Some(current_total),
        since_join_total,
        points,
    }
}

fn select_baseline<F>(
    rows: &[HistoryRow],
    recruit_since: DateTime<Utc>,
    metric: &F,
) -> Option<(DateTime<Utc>, i64)>
where
    F: Fn(&HistoryRow) -> Option<i64>,
{
    rows.iter()
        .find(|row| row.scraped_at >= recruit_since && metric(row).is_some())
        .and_then(|row| metric(row).map(|value| (row.scraped_at, value)))
        .or_else(|| {
            rows.iter()
                .rev()
                .find(|row| row.scraped_at < recruit_since && metric(row).is_some())
                .and_then(|row| metric(row).map(|value| (row.scraped_at, value)))
        })
}

fn bucket_cumulative_points<F>(
    rows: &[HistoryRow],
    recruit_since: DateTime<Utc>,
    generated_at: DateTime<Utc>,
    baseline_total: i64,
    metric: F,
) -> Vec<MetricPoint>
where
    F: Fn(&HistoryRow) -> Option<i64>,
{
    let mut bucket_values = BTreeMap::new();
    bucket_values.insert(recruit_since, 0i64);

    for row in rows.iter().filter(|row| row.scraped_at >= recruit_since) {
        let Some(total) = metric(row) else {
            continue;
        };
        let bucket = bucket_start(recruit_since, row.scraped_at);
        let delta = (total - baseline_total).max(0);
        bucket_values
            .entry(bucket)
            .and_modify(|value| *value = (*value).max(delta))
            .or_insert(delta);
    }

    let mut points = vec![MetricPoint {
        timestamp: recruit_since,
        value: 0,
    }];
    let mut last_value = 0i64;
    let final_bucket = bucket_start(recruit_since, generated_at);
    let mut cursor = recruit_since + Duration::hours(CHART_BUCKET_HOURS);

    while cursor <= final_bucket {
        let previous_bucket = cursor - Duration::hours(CHART_BUCKET_HOURS);
        if let Some(value) = bucket_values.get(&previous_bucket) {
            last_value = last_value.max(*value);
        }
        points.push(MetricPoint {
            timestamp: cursor,
            value: last_value,
        });
        cursor += Duration::hours(CHART_BUCKET_HOURS);
    }

    if let Some(value) = bucket_values.get(&final_bucket) {
        last_value = last_value.max(*value);
    }

    if points.last().map(|point| point.timestamp) != Some(generated_at) {
        points.push(MetricPoint {
            timestamp: generated_at,
            value: last_value,
        });
    }

    points
}

fn bucket_start(anchor: DateTime<Utc>, timestamp: DateTime<Utc>) -> DateTime<Utc> {
    if timestamp <= anchor {
        return anchor;
    }

    let seconds = (timestamp - anchor).num_seconds();
    let bucket_secs = CHART_BUCKET_HOURS * 60 * 60;
    anchor + Duration::seconds((seconds / bucket_secs) * bucket_secs)
}

pub fn render_combined_chart(report: &ActivityReport) -> Result<Vec<u8>> {
    let fonts = ChartFonts::load()?;
    let mut image = RgbaImage::from_pixel(WIDTH, panel_stack_height(2), BG);

    draw_header(&mut image, &fonts, report);

    let first_panel_y = HEADER_HEIGHT;
    draw_metric_panel(
        &mut image,
        &fonts,
        Rect::at(24, first_panel_y).of_size(WIDTH - 48, PANEL_HEIGHT as u32),
        &report.raids,
        report.recruit_since,
        report.generated_at,
        RAID_LINE,
    );
    draw_metric_panel(
        &mut image,
        &fonts,
        Rect::at(24, first_panel_y + PANEL_HEIGHT + PANEL_GAP)
            .of_size(WIDTH - 48, PANEL_HEIGHT as u32),
        &report.wars,
        report.recruit_since,
        report.generated_at,
        WAR_LINE,
    );

    let mut bytes = Vec::new();
    let mut cursor = Cursor::new(&mut bytes);
    DynamicImage::ImageRgba8(image)
        .write_to(&mut cursor, ImageFormat::Png)
        .context("failed to encode activity chart as PNG")?;
    Ok(bytes)
}

pub fn render_player_stats_page(report: &PlayerStatsPageReport) -> Result<Vec<u8>> {
    let fonts = ChartFonts::load()?;
    let mut image = RgbaImage::from_pixel(WIDTH, panel_stack_height(report.metrics.len()), BG);

    draw_player_stats_header(&mut image, &fonts, report);

    let first_panel_y = HEADER_HEIGHT;
    for (index, metric) in report.metrics.iter().enumerate() {
        let panel_y = first_panel_y + index as i32 * (PANEL_HEIGHT + PANEL_GAP);
        draw_stats_metric_panel(
            &mut image,
            &fonts,
            Rect::at(24, panel_y).of_size(WIDTH - 48, PANEL_HEIGHT as u32),
            metric,
            report.generated_at,
        );
    }

    let mut bytes = Vec::new();
    let mut cursor = Cursor::new(&mut bytes);
    DynamicImage::ImageRgba8(image)
        .write_to(&mut cursor, ImageFormat::Png)
        .context("failed to encode player stats chart as PNG")?;
    Ok(bytes)
}

fn draw_header(image: &mut RgbaImage, fonts: &ChartFonts, report: &ActivityReport) {
    let latest_scrape = report.latest_scraped_at.unwrap_or(report.generated_at);
    draw_text(
        image,
        fonts,
        36,
        26,
        38.0,
        "Recruit Activity Since Join",
        GOLD_LIGHT,
        FontWeight::Bold,
        TextAlign::Left,
    );
    draw_text(
        image,
        fonts,
        36,
        72,
        16.0,
        &format!(
            "{}  |  joined {}  |  updated {}",
            report.display_name,
            sanitize_label(&report.recruit_since.format("%b %d %H:%M UTC").to_string()),
            sanitize_label(&latest_scrape.format("%b %d %H:%M UTC").to_string()),
        ),
        TEXT_PRIMARY,
        FontWeight::Regular,
        TextAlign::Left,
    );

    draw_text(
        image,
        fonts,
        36,
        104,
        18.0,
        &format!(
            "Raids  {} total / {} since join",
            format_metric_value(report.raids.current_total),
            format_metric_value(report.raids.since_join_total),
        ),
        RAID_LINE,
        FontWeight::Bold,
        TextAlign::Left,
    );
    draw_text(
        image,
        fonts,
        WIDTH as i32 - 36,
        104,
        18.0,
        &format!(
            "Wars  {} total / {} since join",
            format_metric_value(report.wars.current_total),
            format_metric_value(report.wars.since_join_total),
        ),
        WAR_LINE,
        FontWeight::Bold,
        TextAlign::Right,
    );

    draw_line_segment_mut(
        image,
        (36.0, 132.0),
        ((WIDTH as i32 - 36) as f32, 132.0),
        GOLD_DARK,
    );
}

fn draw_player_stats_header(
    image: &mut RgbaImage,
    fonts: &ChartFonts,
    report: &PlayerStatsPageReport,
) {
    let latest_scrape = report.latest_scraped_at.unwrap_or(report.generated_at);
    draw_text(
        image,
        fonts,
        36,
        26,
        38.0,
        "Player Stats History",
        GOLD_LIGHT,
        FontWeight::Bold,
        TextAlign::Left,
    );
    draw_text(
        image,
        fonts,
        36,
        72,
        16.0,
        &format!(
            "{}  |  page {}/{}  |  {}",
            report.display_name,
            report.page_number(),
            report.total_pages(),
            report.page.title(),
        ),
        TEXT_PRIMARY,
        FontWeight::Regular,
        TextAlign::Left,
    );
    draw_text(
        image,
        fonts,
        36,
        104,
        18.0,
        &format!(
            "Updated {}  |  use buttons below to switch page",
            sanitize_label(&latest_scrape.format("%b %d %H:%M UTC").to_string())
        ),
        GOLD,
        FontWeight::Bold,
        TextAlign::Left,
    );

    draw_line_segment_mut(
        image,
        (36.0, 132.0),
        ((WIDTH as i32 - 36) as f32, 132.0),
        GOLD_DARK,
    );
}

fn draw_metric_panel(
    image: &mut RgbaImage,
    fonts: &ChartFonts,
    rect: Rect,
    report: &MetricReport,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    line_color: Rgba<u8>,
) {
    draw_filled_rect_mut(image, rect, PANEL_BG);
    draw_hollow_rect_mut(image, rect, PANEL_BORDER);

    draw_text(
        image,
        fonts,
        rect.left() + 20,
        rect.top() + 18,
        24.0,
        report.title,
        GOLD,
        FontWeight::Bold,
        TextAlign::Left,
    );
    draw_text(
        image,
        fonts,
        rect.left() + 20,
        rect.top() + 48,
        13.0,
        &format!(
            "Start {}  |  End {}  |  Delta {}",
            format_metric_value(report.start_total()),
            format_metric_value(report.current_total),
            format_delta_value(report.since_join_total),
        ),
        TEXT_MUTED,
        FontWeight::Regular,
        TextAlign::Left,
    );

    if report.points.is_empty() {
        draw_text(
            image,
            fonts,
            rect.left() + 20,
            rect.top() + 110,
            18.0,
            "No tracked history available",
            TEXT_MUTED,
            FontWeight::Regular,
            TextAlign::Left,
        );
        return;
    }

    let plot_left = rect.left() + PLOT_LEFT_PAD;
    let plot_top = rect.top() + PLOT_TOP_PAD;
    let plot_width = rect.width() as i32 - PLOT_LEFT_PAD - PLOT_RIGHT_PAD;
    let plot_height = rect.height() as i32 - PLOT_TOP_PAD - PLOT_BOTTOM_PAD;
    let plot_rect = Rect::at(plot_left, plot_top).of_size(plot_width as u32, plot_height as u32);

    draw_filled_rect_mut(image, plot_rect, PLOT_BG);
    draw_hollow_rect_mut(image, plot_rect, AXIS);
    draw_join_marker(image, fonts, plot_rect, start);

    let axis = normalize_zero_based_axis(
        report
            .points
            .iter()
            .map(|point| point.value)
            .max()
            .unwrap_or(0),
    );
    for i in 0..=4 {
        let ratio = i as f32 / 4.0;
        let y = plot_top + plot_height - ((plot_height as f32 * ratio).round() as i32);
        draw_line_segment_mut(
            image,
            (plot_left as f32, y as f32),
            ((plot_left + plot_width) as f32, y as f32),
            GRID,
        );
        let value = (axis.min as f32 + axis.span() as f32 * ratio).round() as i64;
        draw_text(
            image,
            fonts,
            rect.left() + 16,
            y - 9,
            13.0,
            &value.to_string(),
            TEXT_MUTED,
            FontWeight::Regular,
            TextAlign::Left,
        );
    }

    let total_seconds = (end - start).num_seconds().max(1) as f32;
    let mut previous = None;

    for point in &report.points {
        let x_ratio = (point.timestamp - start).num_seconds().max(0) as f32 / total_seconds;
        let y_ratio = if axis.span() == 0 {
            0.0
        } else {
            (point.value - axis.min) as f32 / axis.span() as f32
        };
        let x = plot_left + ((plot_width as f32 * x_ratio).round() as i32);
        let y = plot_top + plot_height - ((plot_height as f32 * y_ratio).round() as i32);

        if let Some((prev_x, prev_y)) = previous {
            draw_line_segment_mut(
                image,
                (prev_x as f32, prev_y as f32),
                (x as f32, y as f32),
                line_color,
            );
        }

        draw_filled_rect_mut(image, Rect::at(x - 2, y - 2).of_size(5, 5), line_color);

        previous = Some((x, y));
    }

    let midpoint = start + Duration::seconds((end - start).num_seconds() / 2);
    draw_time_label(
        image,
        fonts,
        plot_left,
        plot_top + plot_height + 12,
        start,
        "Joined",
        GOLD,
        TextAlign::Left,
    );
    draw_time_label(
        image,
        fonts,
        plot_left + (plot_width / 2),
        plot_top + plot_height + 12,
        midpoint,
        None,
        TEXT_MUTED,
        TextAlign::Center,
    );
    draw_time_label(
        image,
        fonts,
        plot_left + plot_width,
        plot_top + plot_height + 12,
        end,
        None,
        TEXT_MUTED,
        TextAlign::Right,
    );
}

fn draw_stats_metric_panel(
    image: &mut RgbaImage,
    fonts: &ChartFonts,
    rect: Rect,
    report: &StatsMetricReport,
    generated_at: DateTime<Utc>,
) {
    draw_filled_rect_mut(image, rect, PANEL_BG);
    draw_hollow_rect_mut(image, rect, PANEL_BORDER);

    draw_text(
        image,
        fonts,
        rect.left() + 20,
        rect.top() + 18,
        24.0,
        report.title,
        GOLD,
        FontWeight::Bold,
        TextAlign::Left,
    );
    draw_text(
        image,
        fonts,
        rect.left() + 20,
        rect.top() + 48,
        13.0,
        &format!(
            "Start {}  |  End {}  |  Delta {}",
            format_metric_value(report.start_total()),
            format_metric_value(report.current_total),
            format_delta_value(report.change_total),
        ),
        TEXT_MUTED,
        FontWeight::Regular,
        TextAlign::Left,
    );

    if report.points.is_empty() {
        draw_text(
            image,
            fonts,
            rect.left() + 20,
            rect.top() + 110,
            18.0,
            "No tracked history available",
            TEXT_MUTED,
            FontWeight::Regular,
            TextAlign::Left,
        );
        return;
    }

    let plot_left = rect.left() + PLOT_LEFT_PAD;
    let plot_top = rect.top() + PLOT_TOP_PAD;
    let plot_width = rect.width() as i32 - PLOT_LEFT_PAD - PLOT_RIGHT_PAD;
    let plot_height = rect.height() as i32 - PLOT_TOP_PAD - PLOT_BOTTOM_PAD;
    let plot_rect = Rect::at(plot_left, plot_top).of_size(plot_width as u32, plot_height as u32);

    draw_filled_rect_mut(image, plot_rect, PLOT_BG);
    draw_hollow_rect_mut(image, plot_rect, AXIS);

    let min_value = report
        .points
        .iter()
        .map(|point| point.value)
        .min()
        .unwrap_or(0);
    let max_value = report
        .points
        .iter()
        .map(|point| point.value)
        .max()
        .unwrap_or(0);
    let axis = normalize_tight_axis(min_value, max_value);
    for i in 0..=4 {
        let ratio = i as f32 / 4.0;
        let y = plot_top + plot_height - ((plot_height as f32 * ratio).round() as i32);
        draw_line_segment_mut(
            image,
            (plot_left as f32, y as f32),
            ((plot_left + plot_width) as f32, y as f32),
            GRID,
        );
        let value = (axis.min as f32 + axis.span() as f32 * ratio).round() as i64;
        draw_text(
            image,
            fonts,
            rect.left() + 16,
            y - 9,
            13.0,
            &value.to_string(),
            TEXT_MUTED,
            FontWeight::Regular,
            TextAlign::Left,
        );
    }

    let start = report
        .points
        .first()
        .map(|point| point.timestamp)
        .unwrap_or(generated_at);
    let total_seconds = (generated_at - start).num_seconds().max(1) as f32;
    let mut previous = None;

    for point in &report.points {
        let x_ratio = (point.timestamp - start).num_seconds().max(0) as f32 / total_seconds;
        let y_ratio = if axis.span() == 0 {
            0.0
        } else {
            (point.value - axis.min) as f32 / axis.span() as f32
        };
        let x = plot_left + ((plot_width as f32 * x_ratio).round() as i32);
        let y = plot_top + plot_height - ((plot_height as f32 * y_ratio).round() as i32);

        if let Some((prev_x, prev_y)) = previous {
            draw_line_segment_mut(
                image,
                (prev_x as f32, prev_y as f32),
                (x as f32, y as f32),
                report.color,
            );
        }

        draw_filled_rect_mut(image, Rect::at(x - 2, y - 2).of_size(5, 5), report.color);
        previous = Some((x, y));
    }

    let midpoint = start + Duration::seconds((generated_at - start).num_seconds() / 2);
    draw_time_label(
        image,
        fonts,
        plot_left,
        plot_top + plot_height + 12,
        start,
        Some("Start"),
        GOLD,
        TextAlign::Left,
    );
    draw_time_label(
        image,
        fonts,
        plot_left + (plot_width / 2),
        plot_top + plot_height + 12,
        midpoint,
        None,
        TEXT_MUTED,
        TextAlign::Center,
    );
    draw_time_label(
        image,
        fonts,
        plot_left + plot_width,
        plot_top + plot_height + 12,
        generated_at,
        None,
        TEXT_MUTED,
        TextAlign::Right,
    );
}

fn draw_join_marker(
    image: &mut RgbaImage,
    fonts: &ChartFonts,
    plot_rect: Rect,
    recruit_since: DateTime<Utc>,
) {
    let x = plot_rect.left() + 2;
    draw_filled_rect_mut(
        image,
        Rect::at(x, plot_rect.top() + 1).of_size(4, plot_rect.height().saturating_sub(2)),
        JOIN_MARKER,
    );
    draw_filled_rect_mut(image, Rect::at(x - 3, plot_rect.top() + 10).of_size(10, 10), GOLD);
    draw_hollow_rect_mut(
        image,
        Rect::at(x - 4, plot_rect.top() + 9).of_size(12, 12),
        GOLD_LIGHT,
    );

    let title = "JOINED HERE!";
    let timestamp = sanitize_label(&recruit_since.format("%a %b %d %H:%M UTC").to_string());
    let title_size = 13.0;
    let detail_size = 12.0;
    let (title_width, title_height) = measure_text(fonts, FontWeight::Bold, title_size, title);
    let (detail_width, detail_height) =
        measure_text(fonts, FontWeight::Regular, detail_size, &timestamp);
    let badge_width = title_width.max(detail_width) + 20;
    let badge_height = title_height + detail_height + 18;
    let badge_left = plot_rect.left() + 14;
    let badge_rect = Rect::at(badge_left, plot_rect.top() + 12)
        .of_size(badge_width as u32, badge_height as u32);

    draw_filled_rect_mut(image, badge_rect, PANEL_BG);
    draw_hollow_rect_mut(image, badge_rect, GOLD);
    draw_line_segment_mut(
        image,
        ((x + 1) as f32, (plot_rect.top() + 22) as f32),
        (
            (x + 1) as f32,
            (badge_rect.top() + badge_rect.height() as i32 - 2) as f32,
        ),
        GOLD_DARK,
    );
    draw_text(
        image,
        fonts,
        badge_rect.left() + 10,
        badge_rect.top() + 5,
        title_size,
        title,
        GOLD_LIGHT,
        FontWeight::Bold,
        TextAlign::Left,
    );
    draw_text(
        image,
        fonts,
        badge_rect.left() + 10,
        badge_rect.top() + 20,
        detail_size,
        &timestamp,
        TEXT_PRIMARY,
        FontWeight::Regular,
        TextAlign::Left,
    );
}

fn draw_time_label(
    image: &mut RgbaImage,
    fonts: &ChartFonts,
    x: i32,
    y: i32,
    timestamp: DateTime<Utc>,
    prefix: impl Into<Option<&'static str>>,
    color: Rgba<u8>,
    align: TextAlign,
) {
    let prefix = prefix.into();
    let label = match prefix {
        Some(prefix) => format!(
            "{} {}",
            prefix,
            sanitize_label(&timestamp.format("%b %d %H:%M").to_string())
        ),
        None => sanitize_label(&timestamp.format("%b %d %H:%M").to_string()),
    };
    draw_text(
        image,
        fonts,
        x,
        y,
        13.0,
        &label,
        color,
        FontWeight::Regular,
        align,
    );
}

fn normalize_zero_based_axis(value: i64) -> AxisWindow {
    AxisWindow {
        min: 0,
        max: match value {
            0..=3 => 3,
            _ => {
                let padded = ((value as f32) * 1.15).ceil() as i64;
                let mut magnitude = 1i64;
                while magnitude * 10 < padded {
                    magnitude *= 10;
                }
                ((padded + magnitude - 1) / magnitude) * magnitude
            }
        },
    }
}

fn panel_stack_height(panel_count: usize) -> u32 {
    let panel_count = panel_count.max(1) as i32;
    (HEADER_HEIGHT
        + (panel_count * PANEL_HEIGHT)
        + ((panel_count - 1) * PANEL_GAP)
        + CANVAS_BOTTOM_PAD)
        .max(1) as u32
}

fn normalize_tight_axis(min_value: i64, max_value: i64) -> AxisWindow {
    let (mut raw_min, mut raw_max) = if min_value == max_value {
        let pad = ((max_value.max(1) as f32) * 0.08).ceil() as i64;
        let pad = pad.max(2);
        (min_value.saturating_sub((pad / 2).max(1)), max_value + pad)
    } else {
        let spread = (max_value - min_value).max(1);
        let lower_pad = ((spread as f32) * 0.06).ceil() as i64;
        let upper_pad = ((spread as f32) * 0.18).ceil() as i64;
        (
            min_value.saturating_sub(lower_pad.max(1)),
            max_value + upper_pad.max(1),
        )
    };

    raw_min = raw_min.max(0);
    raw_max = raw_max.max(raw_min + 1);

    let step = nice_axis_step(raw_max - raw_min);
    let min = (raw_min / step) * step;
    let max = ((raw_max + step - 1) / step) * step;

    AxisWindow {
        min,
        max: max.max(min + 1),
    }
}

fn nice_axis_step(span: i64) -> i64 {
    let target = (span.max(1) as f64) / 4.0;
    if target <= 1.0 {
        return 1;
    }

    let magnitude = 10f64.powf(target.log10().floor());
    let normalized = target / magnitude;
    let nice = if normalized <= 1.0 {
        1.0
    } else if normalized <= 2.0 {
        2.0
    } else if normalized <= 2.5 {
        2.5
    } else if normalized <= 5.0 {
        5.0
    } else {
        10.0
    };

    (nice * magnitude).round() as i64
}

fn measure_text(
    fonts: &ChartFonts,
    weight: FontWeight,
    size: f32,
    text: &str,
) -> (i32, i32) {
    let font = fonts.font(weight);
    let (width, height) = text_size(PxScale::from(size), font, &sanitize_label(text));
    (width as i32, height as i32)
}

fn draw_text(
    image: &mut RgbaImage,
    fonts: &ChartFonts,
    x: i32,
    y: i32,
    size: f32,
    text: &str,
    color: Rgba<u8>,
    weight: FontWeight,
    align: TextAlign,
) {
    let sanitized = sanitize_label(text);
    let font = fonts.font(weight);
    let scale = PxScale::from(size);
    let (width, _) = text_size(scale, font, &sanitized);
    let draw_x = match align {
        TextAlign::Left => x,
        TextAlign::Center => x - (width as i32 / 2),
        TextAlign::Right => x - width as i32,
    };
    let shadow_x = draw_x + 2;
    let shadow_y = y + 2;

    draw_text_mut(image, SHADOW, shadow_x, shadow_y, scale, font, &sanitized);
    draw_text_mut(image, color, draw_x, y, scale, font, &sanitized);
}

fn sanitize_label(value: &str) -> String {
    value
        .chars()
        .map(|ch| match ch {
            '\n' | '\r' | '\t' => ' ',
            ch if ch.is_ascii() => ch,
            _ => '?',
        })
        .collect()
}

fn format_metric_value(value: Option<i64>) -> String {
    value
        .map(|inner| inner.to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

fn format_delta_value(value: Option<i64>) -> String {
    value
        .map(|inner| format!("{inner:+}"))
        .unwrap_or_else(|| "unknown".to_string())
}

#[cfg(test)]
mod tests {
    use super::{
        ActivityReport, HistoryRow, MetricPoint, MetricReport, PlayerStatsPage,
        PlayerStatsPageReport, PlayerStatsUnavailableReason, StatsMetricReport,
        bucket_cumulative_points, build_metric_report, normalize_tight_axis, panel_stack_height,
        render_combined_chart, render_player_stats_page, select_baseline,
    };
    use chrono::{Duration, TimeZone, Utc};

    fn row(hours: i64, raids: Option<i64>, wars: Option<i64>) -> HistoryRow {
        HistoryRow {
            scraped_at: Utc.with_ymd_and_hms(2026, 3, 1, 0, 0, 0).unwrap() + Duration::hours(hours),
            guild_raid_total: raids,
            wars_total: wars,
        }
    }

    #[test]
    fn select_baseline_prefers_first_point_after_join() {
        let recruit_since = Utc.with_ymd_and_hms(2026, 3, 2, 0, 0, 0).unwrap();
        let rows = vec![
            row(12, Some(8), None),
            row(24, Some(10), None),
            row(30, Some(12), None),
        ];

        let baseline = select_baseline(&rows, recruit_since, &|row| row.guild_raid_total);

        assert_eq!(baseline, Some((row(24, Some(10), None).scraped_at, 10)));
    }

    #[test]
    fn select_baseline_falls_back_to_latest_point_before_join() {
        let recruit_since = Utc.with_ymd_and_hms(2026, 3, 3, 0, 0, 0).unwrap();
        let rows = vec![
            row(12, Some(8), None),
            row(24, Some(10), None),
            row(36, None, None),
        ];

        let baseline = select_baseline(&rows, recruit_since, &|row| row.guild_raid_total);

        assert_eq!(baseline, Some((row(24, Some(10), None).scraped_at, 10)));
    }

    #[test]
    fn bucket_cumulative_points_carries_forward_and_clamps_negative_values() {
        let recruit_since = Utc.with_ymd_and_hms(2026, 3, 2, 0, 0, 0).unwrap();
        let generated_at = recruit_since + Duration::hours(18);
        let rows = vec![
            row(24, Some(10), None),
            row(27, Some(15), None),
            row(39, Some(14), None),
        ];

        let points = bucket_cumulative_points(&rows, recruit_since, generated_at, 10, |row| {
            row.guild_raid_total
        });

        assert_eq!(points[0].value, 0);
        assert_eq!(points[1].value, 5);
        assert_eq!(points[2].value, 5);
        assert_eq!(points.last().unwrap().value, 5);
    }

    #[test]
    fn build_metric_report_uses_latest_numeric_point_as_current_total() {
        let recruit_since = Utc.with_ymd_and_hms(2026, 3, 2, 0, 0, 0).unwrap();
        let generated_at = recruit_since + Duration::hours(12);
        let rows = vec![row(24, Some(10), None), row(30, Some(14), None)];

        let report = build_metric_report(
            "Guild Raids Since Join",
            recruit_since,
            generated_at,
            &rows,
            |row| row.guild_raid_total,
        );

        assert_eq!(report.current_total, Some(14));
        assert_eq!(report.since_join_total, Some(4));
    }

    #[test]
    fn render_combined_chart_emits_png_bytes() {
        let recruit_since = Utc.with_ymd_and_hms(2026, 3, 2, 0, 0, 0).unwrap();
        let generated_at = recruit_since + Duration::hours(12);
        let report = ActivityReport {
            display_name: "PlazmaVolt".to_string(),
            recruit_since,
            generated_at,
            latest_scraped_at: Some(generated_at),
            raids: MetricReport {
                title: "Guild Raids Since Join",
                current_total: Some(18),
                since_join_total: Some(8),
                points: vec![
                    MetricPoint {
                        timestamp: recruit_since,
                        value: 0,
                    },
                    MetricPoint {
                        timestamp: recruit_since + Duration::hours(6),
                        value: 3,
                    },
                    MetricPoint {
                        timestamp: generated_at,
                        value: 8,
                    },
                ],
            },
            wars: MetricReport {
                title: "Wars Since Join",
                current_total: Some(426),
                since_join_total: Some(2),
                points: vec![
                    MetricPoint {
                        timestamp: recruit_since,
                        value: 0,
                    },
                    MetricPoint {
                        timestamp: recruit_since + Duration::hours(6),
                        value: 1,
                    },
                    MetricPoint {
                        timestamp: generated_at,
                        value: 2,
                    },
                ],
            },
        };

        let png = render_combined_chart(&report).expect("chart should render");

        assert!(png.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]));
        assert!(png.len() > 32);
    }

    #[test]
    fn render_player_stats_page_emits_png_bytes() {
        let start = Utc.with_ymd_and_hms(2026, 3, 1, 0, 0, 0).unwrap();
        let generated_at = start + Duration::days(7);
        let report = PlayerStatsPageReport {
            display_name: "PlazmaVolt".to_string(),
            generated_at,
            latest_scraped_at: Some(generated_at),
            page: PlayerStatsPage::Collection,
            unavailable_reason: PlayerStatsUnavailableReason::NoUsablePageHistory,
            metrics: vec![
                StatsMetricReport {
                    title: "Mobs Killed",
                    current_total: Some(5000),
                    change_total: Some(1200),
                    points: vec![
                        MetricPoint {
                            timestamp: start,
                            value: 3800,
                        },
                        MetricPoint {
                            timestamp: start + Duration::days(3),
                            value: 4300,
                        },
                        MetricPoint {
                            timestamp: generated_at,
                            value: 5000,
                        },
                    ],
                    color: super::GOLD_LIGHT,
                },
                StatsMetricReport {
                    title: "Chests Found",
                    current_total: Some(120),
                    change_total: Some(25),
                    points: vec![
                        MetricPoint {
                            timestamp: start,
                            value: 95,
                        },
                        MetricPoint {
                            timestamp: start + Duration::days(4),
                            value: 107,
                        },
                        MetricPoint {
                            timestamp: generated_at,
                            value: 120,
                        },
                    ],
                    color: super::GOLD_DARK,
                },
            ],
        };

        let png = render_player_stats_page(&report).expect("player stats chart should render");

        assert!(png.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]));
        assert!(png.len() > 32);
    }

    #[test]
    fn normalize_tight_axis_avoids_zero_for_high_absolute_totals() {
        let axis = normalize_tight_axis(142, 177);

        assert!(axis.min > 0);
        assert!(axis.min <= 142);
        assert!(axis.max >= 177);
        assert!(axis.span() < 100);
    }

    #[test]
    fn panel_stack_height_matches_header_and_panels() {
        assert_eq!(panel_stack_height(2), 830);
    }
}
