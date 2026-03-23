use serde::Deserialize;
use sqlx::PgPool;
use std::collections::HashMap;
use std::time::Duration;

const WYNNCRAFT_API: &str = "https://api.wynncraft.com/v3";
const REQUEST_DELAY: Duration = Duration::from_millis(200);
const POLL_BATCH_SIZE: usize = 25;
const MIN_POLL_INTERVAL: Duration = Duration::from_secs(15 * 60);
const DEFAULT_RETRY_AFTER_SECS: u64 = 5;

/// Guild response — we only need the member usernames from all ranks.
#[derive(Deserialize)]
struct GuildResponse {
    members: GuildMembers,
}

#[derive(Deserialize)]
struct GuildMembers {
    #[serde(default)]
    owner: HashMap<String, MemberStub>,
    #[serde(default)]
    chief: HashMap<String, MemberStub>,
    #[serde(default)]
    strategist: HashMap<String, MemberStub>,
    #[serde(default)]
    captain: HashMap<String, MemberStub>,
    #[serde(default)]
    recruiter: HashMap<String, MemberStub>,
    #[serde(default)]
    recruit: HashMap<String, MemberStub>,
}

#[derive(Deserialize)]
struct MemberStub {
    uuid: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BatchReservation {
    start_offset: usize,
    batch_size: usize,
    next_offset: usize,
}

/// Player response — we grab globalData as raw JSON plus top-level fields.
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

pub async fn start_poller(db: PgPool, interval_secs: u64) {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .expect("Failed to build HTTP client");

    let requested_interval = Duration::from_secs(interval_secs);
    let effective_interval = MIN_POLL_INTERVAL;

    if requested_interval != MIN_POLL_INTERVAL {
        tracing::warn!(
            "POLL_INTERVAL_SECS={} is overridden for rotating polling; using fixed {}s",
            interval_secs,
            effective_interval.as_secs()
        );
    }

    // Poll no more than once per effective interval, even across restarts.
    loop {
        let mut fallback_sleep = false;

        match next_poll_delay_from_state(&db, effective_interval).await {
            Ok(Some(wait)) => {
                tracing::info!(
                    "Skipping player poll: last run is recent (next in {}s)",
                    wait.as_secs()
                );
                tokio::time::sleep(wait).await;
                continue;
            }
            Ok(None) => {}
            Err(e) => {
                tracing::warn!("Failed to read last poll time from DB, proceeding anyway: {e}");
                fallback_sleep = true;
            }
        }

        if let Err(e) = poll_once(&client, &db).await {
            tracing::error!("Player poll failed: {e}");
            if let Err(mark_err) = mark_poll_attempt(&db).await {
                tracing::warn!("Failed to update poll timestamp after error: {mark_err}");
                fallback_sleep = true;
            }
        }

        if fallback_sleep {
            tokio::time::sleep(effective_interval).await;
        }
    }
}

async fn next_poll_delay_from_state(
    db: &PgPool,
    interval: Duration,
) -> Result<Option<Duration>, sqlx::Error> {
    let latest_update = sqlx::query_scalar::<_, Option<chrono::DateTime<chrono::Utc>>>(
        "SELECT last_polled_at FROM player_poller_state WHERE id = 1",
    )
    .fetch_optional(db)
    .await?
    .flatten();

    Ok(next_poll_delay(latest_update, chrono::Utc::now(), interval))
}

fn next_poll_delay(
    latest_update: Option<chrono::DateTime<chrono::Utc>>,
    now: chrono::DateTime<chrono::Utc>,
    interval: Duration,
) -> Option<Duration> {
    let latest = latest_update?;
    let elapsed = now.signed_duration_since(latest);
    let elapsed_std = elapsed.to_std().unwrap_or(Duration::ZERO);

    if elapsed_std >= interval {
        None
    } else {
        Some(interval - elapsed_std)
    }
}

async fn poll_once(
    client: &reqwest::Client,
    db: &PgPool,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing::info!("Starting player data poll...");

    // 1. Fetch guild to get all member usernames
    let guild_url = format!("{WYNNCRAFT_API}/guild/Sequoia");
    let guild: GuildResponse = client.get(&guild_url).send().await?.json().await?;

    let mut members: Vec<(String, String)> = Vec::new(); // (username, uuid)
    collect_members(&guild.members.owner, &mut members);
    collect_members(&guild.members.chief, &mut members);
    collect_members(&guild.members.strategist, &mut members);
    collect_members(&guild.members.captain, &mut members);
    collect_members(&guild.members.recruiter, &mut members);
    collect_members(&guild.members.recruit, &mut members);

    members.sort_unstable_by(|(a, _), (b, _)| a.cmp(b));
    members.dedup_by(|(a, _), (b, _)| a == b);

    if members.is_empty() {
        tracing::warn!("Guild response contained no members; skipping player poll batch");
        mark_poll_attempt(db).await?;
        return Ok(());
    }

    let reservation = reserve_member_batch(db, members.len(), POLL_BATCH_SIZE).await?;
    let batch_members =
        select_member_batch(&members, reservation.start_offset, reservation.batch_size);

    tracing::info!(
        "Found {} guild members, fetching {} on rotation (offset {} -> {})",
        members.len(),
        batch_members.len(),
        reservation.start_offset,
        reservation.next_offset
    );

    // 2. Fetch each player's full data with delay between requests
    let mut success = 0u32;
    let mut failed = 0u32;

    for (username, _uuid) in &batch_members {
        let player_url = format!("{WYNNCRAFT_API}/player/{username}");

        match client.get(&player_url).send().await {
            Ok(resp) if resp.status().is_success() => match resp.json::<PlayerResponse>().await {
                Ok(player) => {
                    if let Err(e) = upsert_player(db, username, &player).await {
                        tracing::warn!("Failed to upsert {username}: {e}");
                        failed += 1;
                    } else {
                        success += 1;
                    }
                }
                Err(e) => {
                    tracing::warn!("Failed to parse player {username}: {e}");
                    failed += 1;
                }
            },
            Ok(resp) if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS => {
                failed += 1;
                let retry_after = retry_after_delay(&resp);
                tracing::warn!(
                    "Player {username}: HTTP 429 Too Many Requests (backing off for {}s)",
                    retry_after.as_secs()
                );
                tokio::time::sleep(retry_after).await;
            }
            Ok(resp) => {
                tracing::warn!("Player {username}: HTTP {}", resp.status());
                failed += 1;
            }
            Err(e) => {
                tracing::warn!("Player {username}: request failed: {e}");
                failed += 1;
            }
        }

        tokio::time::sleep(REQUEST_DELAY).await;
    }

    tracing::info!(
        "Poll complete: {success} succeeded, {failed} failed ({} members processed)",
        batch_members.len()
    );
    Ok(())
}

async fn mark_poll_attempt(db: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO player_poller_state (id, last_polled_at, updated_at)
        VALUES (1, now(), now())
        ON CONFLICT (id) DO UPDATE SET
            last_polled_at = EXCLUDED.last_polled_at,
            updated_at = now()
        "#,
    )
    .execute(db)
    .await?;

    Ok(())
}

async fn reserve_member_batch(
    db: &PgPool,
    member_count: usize,
    batch_size: usize,
) -> Result<BatchReservation, sqlx::Error> {
    if member_count == 0 || batch_size == 0 {
        return Ok(BatchReservation {
            start_offset: 0,
            batch_size: 0,
            next_offset: 0,
        });
    }

    let mut tx = db.begin().await?;

    sqlx::query(
        r#"
        INSERT INTO player_poller_state (id)
        VALUES (1)
        ON CONFLICT (id) DO NOTHING
        "#,
    )
    .execute(&mut *tx)
    .await?;

    let current_offset: i64 = sqlx::query_scalar(
        "SELECT next_member_offset FROM player_poller_state WHERE id = 1 FOR UPDATE",
    )
    .fetch_one(&mut *tx)
    .await?;

    let reservation = compute_batch_reservation(current_offset, member_count, batch_size);

    sqlx::query(
        r#"
        UPDATE player_poller_state
        SET next_member_offset = $1,
            last_polled_at = now(),
            last_member_count = $2,
            updated_at = now()
        WHERE id = 1
        "#,
    )
    .bind(reservation.next_offset as i64)
    .bind(member_count.min(i32::MAX as usize) as i32)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(reservation)
}

fn compute_batch_reservation(
    current_offset: i64,
    member_count: usize,
    batch_size: usize,
) -> BatchReservation {
    if member_count == 0 || batch_size == 0 {
        return BatchReservation {
            start_offset: 0,
            batch_size: 0,
            next_offset: 0,
        };
    }

    let start_offset = normalize_offset(current_offset, member_count);
    let effective_batch_size = batch_size.min(member_count);
    let next_offset = (start_offset + effective_batch_size) % member_count;

    BatchReservation {
        start_offset,
        batch_size: effective_batch_size,
        next_offset,
    }
}

fn normalize_offset(offset: i64, len: usize) -> usize {
    if len == 0 {
        return 0;
    }

    let len_i64 = len as i64;
    let normalized = ((offset % len_i64) + len_i64) % len_i64;
    normalized as usize
}

fn select_member_batch(
    members: &[(String, String)],
    start_offset: usize,
    batch_size: usize,
) -> Vec<(String, String)> {
    if members.is_empty() || batch_size == 0 {
        return Vec::new();
    }

    let count = batch_size.min(members.len());
    (0..count)
        .map(|i| members[(start_offset + i) % members.len()].clone())
        .collect()
}

fn retry_after_delay(resp: &reqwest::Response) -> Duration {
    let header_value = resp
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

fn collect_members(rank: &HashMap<String, MemberStub>, out: &mut Vec<(String, String)>) {
    for (name, stub) in rank {
        out.push((name.clone(), stub.uuid.clone()));
    }
}

async fn upsert_player(
    db: &PgPool,
    username: &str,
    player: &PlayerResponse,
) -> Result<(), sqlx::Error> {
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

    sqlx::query(
        r#"
        INSERT INTO player_data (username, uuid, global_data, playtime, first_join, last_join, online, server, updated_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, now())
        ON CONFLICT (username) DO UPDATE SET
            uuid = EXCLUDED.uuid,
            global_data = EXCLUDED.global_data,
            playtime = EXCLUDED.playtime,
            first_join = EXCLUDED.first_join,
            last_join = EXCLUDED.last_join,
            online = EXCLUDED.online,
            server = EXCLUDED.server,
            updated_at = now()
        "#,
    )
    .bind(username)
    .bind(&player.uuid)
    .bind(&player.global_data)
    .bind(playtime)
    .bind(first_join)
    .bind(last_join)
    .bind(player.online)
    .bind(&player.server)
    .execute(db)
    .await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn collect_members_appends_all_name_uuid_pairs() {
        let mut rank = HashMap::new();
        rank.insert(
            "Alice".to_string(),
            MemberStub {
                uuid: "uuid-a".to_string(),
            },
        );
        rank.insert(
            "Bob".to_string(),
            MemberStub {
                uuid: "uuid-b".to_string(),
            },
        );

        let mut out = vec![("Existing".to_string(), "uuid-e".to_string())];
        collect_members(&rank, &mut out);

        assert_eq!(out.len(), 3);
        assert!(out.contains(&("Alice".to_string(), "uuid-a".to_string())));
        assert!(out.contains(&("Bob".to_string(), "uuid-b".to_string())));
        assert!(out.contains(&("Existing".to_string(), "uuid-e".to_string())));
    }

    #[test]
    fn compute_batch_reservation_wraps_and_limits_batch_size() {
        let reservation = compute_batch_reservation(48, 50, 25);
        assert_eq!(
            reservation,
            BatchReservation {
                start_offset: 48,
                batch_size: 25,
                next_offset: 23,
            }
        );

        let small_guild = compute_batch_reservation(5, 8, 25);
        assert_eq!(
            small_guild,
            BatchReservation {
                start_offset: 5,
                batch_size: 8,
                next_offset: 5,
            }
        );
    }

    #[test]
    fn normalize_offset_handles_negative_values() {
        assert_eq!(normalize_offset(-1, 10), 9);
        assert_eq!(normalize_offset(-21, 10), 9);
    }

    #[test]
    fn select_member_batch_wraps_across_end_of_list() {
        let members = vec![
            ("A".to_string(), "uuid-a".to_string()),
            ("B".to_string(), "uuid-b".to_string()),
            ("C".to_string(), "uuid-c".to_string()),
            ("D".to_string(), "uuid-d".to_string()),
        ];

        let batch = select_member_batch(&members, 3, 3);
        assert_eq!(
            batch,
            vec![
                ("D".to_string(), "uuid-d".to_string()),
                ("A".to_string(), "uuid-a".to_string()),
                ("B".to_string(), "uuid-b".to_string()),
            ]
        );
    }

    #[test]
    fn next_poll_delay_returns_none_when_no_prior_update_exists() {
        let now = chrono::Utc::now();
        assert_eq!(next_poll_delay(None, now, Duration::from_secs(3600)), None);
    }

    #[test]
    fn next_poll_delay_returns_remaining_when_last_update_is_recent() {
        let now = chrono::Utc
            .with_ymd_and_hms(2026, 3, 1, 12, 0, 0)
            .single()
            .expect("valid timestamp");
        let latest = chrono::Utc
            .with_ymd_and_hms(2026, 3, 1, 11, 45, 0)
            .single()
            .expect("valid timestamp");

        let delay = next_poll_delay(Some(latest), now, Duration::from_secs(3600));
        assert_eq!(delay, Some(Duration::from_secs(45 * 60)));
    }

    #[test]
    fn next_poll_delay_returns_none_when_interval_has_elapsed() {
        let now = chrono::Utc
            .with_ymd_and_hms(2026, 3, 1, 12, 0, 0)
            .single()
            .expect("valid timestamp");
        let latest = chrono::Utc
            .with_ymd_and_hms(2026, 3, 1, 10, 30, 0)
            .single()
            .expect("valid timestamp");

        assert_eq!(
            next_poll_delay(Some(latest), now, Duration::from_secs(3600)),
            None
        );
    }

    #[test]
    fn parse_retry_after_uses_header_seconds_when_present() {
        assert_eq!(parse_retry_after(Some("12")), Duration::from_secs(12));
    }

    #[test]
    fn parse_retry_after_falls_back_to_default_for_invalid_values() {
        assert_eq!(
            parse_retry_after(Some("not-a-number")),
            Duration::from_secs(DEFAULT_RETRY_AFTER_SECS)
        );
        assert_eq!(
            parse_retry_after(None),
            Duration::from_secs(DEFAULT_RETRY_AFTER_SECS)
        );
    }
}
