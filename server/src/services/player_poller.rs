use serde::Deserialize;
use sqlx::PgPool;
use std::collections::HashMap;
use std::time::Duration;

const WYNNCRAFT_API: &str = "https://api.wynncraft.com/v3";
const REQUEST_DELAY: Duration = Duration::from_millis(200);
const MIN_POLL_INTERVAL: Duration = Duration::from_secs(60 * 60);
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
    let effective_interval = std::cmp::max(requested_interval, MIN_POLL_INTERVAL);

    if requested_interval < MIN_POLL_INTERVAL {
        tracing::warn!(
            "POLL_INTERVAL_SECS={} is below the enforced minimum ({}s); using {}s",
            interval_secs,
            MIN_POLL_INTERVAL.as_secs(),
            effective_interval.as_secs()
        );
    }

    // Poll no more than once per effective interval, even across restarts.
    loop {
        match next_poll_delay_from_db(&db, effective_interval).await {
            Ok(Some(wait)) => {
                tracing::info!(
                    "Skipping player poll: last successful update is recent (next in {}s)",
                    wait.as_secs()
                );
                tokio::time::sleep(wait).await;
                continue;
            }
            Ok(None) => {}
            Err(e) => {
                tracing::warn!("Failed to read last poll time from DB, proceeding anyway: {e}");
            }
        }

        if let Err(e) = poll_once(&client, &db).await {
            tracing::error!("Player poll failed: {e}");
        }
        tokio::time::sleep(effective_interval).await;
    }
}

async fn next_poll_delay_from_db(
    db: &PgPool,
    interval: Duration,
) -> Result<Option<Duration>, sqlx::Error> {
    let latest_update: Option<chrono::DateTime<chrono::Utc>> =
        sqlx::query_scalar("SELECT MAX(updated_at) FROM player_data")
            .fetch_one(db)
            .await?;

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
) -> Result<(), Box<dyn std::error::Error>> {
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

    tracing::info!(
        "Found {} guild members, fetching player data...",
        members.len()
    );

    // 2. Fetch each player's full data with delay between requests
    let mut success = 0u32;
    let mut failed = 0u32;

    for (username, _uuid) in &members {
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

    tracing::info!("Poll complete: {success} succeeded, {failed} failed");
    Ok(())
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
