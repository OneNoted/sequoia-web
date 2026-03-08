use std::collections::BTreeMap;
use std::io::Cursor;

use anyhow::{Context, Result};
use chrono::{DateTime, Duration, Utc};
use font8x8::{BASIC_FONTS, UnicodeFonts};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use imageproc::drawing::{draw_filled_rect_mut, draw_hollow_rect_mut, draw_line_segment_mut};
use imageproc::rect::Rect;
use sqlx::PgPool;

const WIDTH: u32 = 1200;
const HEIGHT: u32 = 900;
const HEADER_HEIGHT: i32 = 130;
const PANEL_GAP: i32 = 24;
const PANEL_HEIGHT: i32 = 320;
const PLOT_LEFT_PAD: i32 = 84;
const PLOT_RIGHT_PAD: i32 = 24;
const PLOT_TOP_PAD: i32 = 58;
const PLOT_BOTTOM_PAD: i32 = 48;
const CHART_BUCKET_HOURS: i64 = 6;

const BG: Rgba<u8> = Rgba([8, 12, 22, 255]);
const PANEL_BG: Rgba<u8> = Rgba([16, 24, 39, 255]);
const PANEL_BORDER: Rgba<u8> = Rgba([61, 92, 148, 255]);
const GRID: Rgba<u8> = Rgba([55, 78, 116, 255]);
const TEXT_PRIMARY: Rgba<u8> = Rgba([236, 242, 255, 255]);
const TEXT_MUTED: Rgba<u8> = Rgba([152, 170, 204, 255]);
const RAID_LINE: Rgba<u8> = Rgba([122, 217, 255, 255]);
const WAR_LINE: Rgba<u8> = Rgba([255, 166, 102, 255]);
const AXIS: Rgba<u8> = Rgba([87, 122, 186, 255]);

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
    let mut image = RgbaImage::from_pixel(WIDTH, HEIGHT, BG);

    draw_header(&mut image, report);

    let first_panel_y = HEADER_HEIGHT;
    draw_metric_panel(
        &mut image,
        Rect::at(24, first_panel_y).of_size(WIDTH - 48, PANEL_HEIGHT as u32),
        &report.raids,
        report.recruit_since,
        report.generated_at,
        RAID_LINE,
    );
    draw_metric_panel(
        &mut image,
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

fn draw_header(image: &mut RgbaImage, report: &ActivityReport) {
    let latest_scrape = report.latest_scraped_at.unwrap_or(report.generated_at);
    draw_text(
        image,
        36,
        28,
        3,
        "Recruit Activity Since Join",
        TEXT_PRIMARY,
    );
    draw_text(
        image,
        36,
        68,
        2,
        &format!(
            "{} | joined {} | updated {}",
            report.display_name,
            sanitize_label(&report.recruit_since.format("%b %d %H:%M UTC").to_string()),
            sanitize_label(&latest_scrape.format("%b %d %H:%M UTC").to_string()),
        ),
        TEXT_MUTED,
    );

    draw_text(
        image,
        36,
        102,
        2,
        &format!(
            "Raids: {} total / {} since join",
            format_metric_value(report.raids.current_total),
            format_metric_value(report.raids.since_join_total),
        ),
        RAID_LINE,
    );
    draw_text(
        image,
        620,
        102,
        2,
        &format!(
            "Wars: {} total / {} since join",
            format_metric_value(report.wars.current_total),
            format_metric_value(report.wars.since_join_total),
        ),
        WAR_LINE,
    );
}

fn draw_metric_panel(
    image: &mut RgbaImage,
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
        rect.left() + 20,
        rect.top() + 18,
        2,
        report.title,
        TEXT_PRIMARY,
    );
    draw_text(
        image,
        rect.left() + 20,
        rect.top() + 42,
        1,
        &format!(
            "current {} | since join {}",
            format_metric_value(report.current_total),
            format_metric_value(report.since_join_total),
        ),
        TEXT_MUTED,
    );

    if report.points.is_empty() {
        draw_text(
            image,
            rect.left() + 20,
            rect.top() + 110,
            2,
            "No tracked history available",
            TEXT_MUTED,
        );
        return;
    }

    let plot_left = rect.left() + PLOT_LEFT_PAD;
    let plot_top = rect.top() + PLOT_TOP_PAD;
    let plot_width = rect.width() as i32 - PLOT_LEFT_PAD - PLOT_RIGHT_PAD;
    let plot_height = rect.height() as i32 - PLOT_TOP_PAD - PLOT_BOTTOM_PAD;
    let plot_rect = Rect::at(plot_left, plot_top).of_size(plot_width as u32, plot_height as u32);

    draw_filled_rect_mut(image, plot_rect, Rgba([12, 19, 31, 255]));
    draw_hollow_rect_mut(image, plot_rect, AXIS);

    let max_value = normalize_y_max(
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
        let value = ((max_value as f32 * ratio).round()) as i64;
        draw_text(
            image,
            rect.left() + 16,
            y - 4,
            1,
            &value.to_string(),
            TEXT_MUTED,
        );
    }

    let total_seconds = (end - start).num_seconds().max(1) as f32;
    let mut previous = None;

    for point in &report.points {
        let x_ratio = (point.timestamp - start).num_seconds().max(0) as f32 / total_seconds;
        let y_ratio = if max_value == 0 {
            0.0
        } else {
            point.value as f32 / max_value as f32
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
    draw_time_label(image, plot_left, plot_top + plot_height + 14, start);
    draw_time_label(
        image,
        plot_left + (plot_width / 2) - 36,
        plot_top + plot_height + 14,
        midpoint,
    );
    draw_time_label(
        image,
        plot_left + plot_width - 72,
        plot_top + plot_height + 14,
        end,
    );
}

fn draw_time_label(image: &mut RgbaImage, x: i32, y: i32, timestamp: DateTime<Utc>) {
    let label = sanitize_label(&timestamp.format("%b %d %H:%M").to_string());
    draw_text(image, x, y, 1, &label, TEXT_MUTED);
}

fn normalize_y_max(value: i64) -> i64 {
    match value {
        0..=3 => 3,
        _ => {
            let mut magnitude = 1i64;
            while magnitude * 10 < value {
                magnitude *= 10;
            }
            ((value + magnitude - 1) / magnitude) * magnitude
        }
    }
}

fn draw_text(image: &mut RgbaImage, x: i32, y: i32, scale: i32, text: &str, color: Rgba<u8>) {
    let mut cursor_x = x;
    for ch in sanitize_label(text).chars() {
        let glyph = BASIC_FONTS
            .get(ch)
            .or_else(|| BASIC_FONTS.get('?'))
            .unwrap_or([0; 8]);

        for (row_index, row) in glyph.iter().enumerate() {
            for col in 0..8 {
                if row & (1 << col) == 0 {
                    continue;
                }

                for dy in 0..scale {
                    for dx in 0..scale {
                        let px = cursor_x + (col * scale) + dx;
                        let py = y + (row_index as i32 * scale) + dy;
                        if px >= 0
                            && py >= 0
                            && (px as u32) < image.width()
                            && (py as u32) < image.height()
                        {
                            image.put_pixel(px as u32, py as u32, color);
                        }
                    }
                }
            }
        }

        cursor_x += 8 * scale + scale;
    }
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

#[cfg(test)]
mod tests {
    use super::{HistoryRow, bucket_cumulative_points, build_metric_report, select_baseline};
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
}
