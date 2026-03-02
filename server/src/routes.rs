use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

use sequoia_home_shared::{CompletionGroup, GlobalData, PlayerStats, PlayersResponse, PvpStats};

use crate::state::AppState;

#[derive(sqlx::FromRow)]
struct PlayerDataRow {
    username: String,
    uuid: String,
    global_data: Value,
    playtime: Option<f32>,
    online: bool,
    server: Option<String>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildDataResponse {
    pub uuid: String,
    pub name: String,
    pub prefix: String,
    pub level: u32,
    pub xp_percent: u32,
    pub territories: u32,
    pub wars: u64,
    pub created: String,
    pub members: GuildMembersResponse,
    pub online: u32,
    pub banner: Option<GuildBannerResponse>,
    pub season_ranks: Option<HashMap<String, SeasonRankResponse>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GuildMembersResponse {
    pub total: u32,
    pub owner: HashMap<String, MemberEntryResponse>,
    pub chief: HashMap<String, MemberEntryResponse>,
    pub strategist: HashMap<String, MemberEntryResponse>,
    pub captain: HashMap<String, MemberEntryResponse>,
    pub recruiter: HashMap<String, MemberEntryResponse>,
    pub recruit: HashMap<String, MemberEntryResponse>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberEntryResponse {
    pub uuid: String,
    pub online: bool,
    pub server: Option<String>,
    pub contributed: i64,
    pub contribution_rank: u32,
    pub joined: String,
    pub guild_raids: Option<GuildRaidsResponse>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GuildRaidsResponse {
    pub total: u32,
    pub list: HashMap<String, u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildBannerResponse {
    pub base: String,
    pub tier: u32,
    pub structure: String,
    pub layers: Vec<BannerLayerResponse>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BannerLayerResponse {
    pub colour: String,
    pub pattern: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonRankResponse {
    pub rating: i64,
    pub final_territories: u32,
}

fn empty_players_response() -> PlayersResponse {
    PlayersResponse {
        players: HashMap::new(),
        updated_at: None,
    }
}

fn empty_guild_members() -> GuildMembersResponse {
    GuildMembersResponse {
        total: 0,
        owner: HashMap::new(),
        chief: HashMap::new(),
        strategist: HashMap::new(),
        captain: HashMap::new(),
        recruiter: HashMap::new(),
        recruit: HashMap::new(),
    }
}

fn empty_guild_response() -> GuildDataResponse {
    GuildDataResponse {
        uuid: "00000000-0000-0000-0000-000000000000".to_string(),
        name: "Sequoia".to_string(),
        prefix: "SEQ".to_string(),
        level: 0,
        xp_percent: 0,
        territories: 0,
        wars: 0,
        created: "1970-01-01T00:00:00Z".to_string(),
        members: empty_guild_members(),
        online: 0,
        banner: None,
        season_ranks: None,
    }
}

fn parse_u32(value: Option<&Value>) -> u32 {
    value
        .and_then(Value::as_u64)
        .map(|n| n.min(u32::MAX as u64) as u32)
        .unwrap_or(0)
}

fn first_key<'a>(value: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().find_map(|key| value.get(key))
}

fn parse_completion_group(value: Option<&Value>) -> CompletionGroup {
    let total = parse_u32(value.and_then(|v| v.get("total")));
    let list = value
        .and_then(|v| v.get("list"))
        .and_then(Value::as_object)
        .map(|obj| {
            obj.iter()
                .map(|(k, v)| (k.clone(), parse_u32(Some(v))))
                .collect::<HashMap<String, u32>>()
        })
        .unwrap_or_default();

    CompletionGroup { total, list }
}

fn parse_global_data(value: &Value) -> GlobalData {
    let wars = parse_u32(first_key(value, &["wars"]));
    let total_level = parse_u32(first_key(value, &["total_level", "totalLevel"]));
    let mobs_killed = parse_u32(first_key(
        value,
        &["mobs_killed", "mobsKilled", "killedMobs"],
    ));
    let chests_found = parse_u32(first_key(value, &["chests_found", "chestsFound"]));
    let quests = parse_u32(first_key(value, &["quests", "completedQuests"]));

    let dungeons = parse_completion_group(first_key(value, &["dungeons"]));
    let raids = parse_completion_group(first_key(value, &["raids"]));

    let pvp_value = first_key(value, &["pvp"]);
    let pvp = PvpStats {
        kills: parse_u32(pvp_value.and_then(|v| v.get("kills"))),
        deaths: parse_u32(pvp_value.and_then(|v| v.get("deaths"))),
    };

    GlobalData {
        wars,
        total_level,
        mobs_killed,
        chests_found,
        dungeons,
        raids,
        quests,
        pvp,
    }
}

fn row_to_player_stats(row: PlayerDataRow) -> PlayerStats {
    PlayerStats {
        username: row.username,
        uuid: row.uuid,
        global_data: parse_global_data(&row.global_data),
        playtime: row.playtime.map(|v| v as f64),
        online: row.online,
        server: row.server,
        updated_at: row.updated_at.to_rfc3339(),
    }
}

pub async fn get_players(
    State(state): State<AppState>,
) -> Result<Json<PlayersResponse>, StatusCode> {
    let rows: Vec<PlayerDataRow> = sqlx::query_as(
        r#"
        SELECT username, uuid, global_data, playtime, online, server, updated_at
        FROM player_data
        WHERE is_current_member = true
        ORDER BY username ASC
        "#,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to query player_data: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    if rows.is_empty() {
        return Ok(Json(empty_players_response()));
    }

    let updated_at = rows
        .iter()
        .map(|r| r.updated_at)
        .max()
        .map(|t| t.to_rfc3339());

    let players = rows
        .into_iter()
        .map(|row| {
            let key = row.username.clone();
            (key, row_to_player_stats(row))
        })
        .collect::<HashMap<String, PlayerStats>>();

    Ok(Json(PlayersResponse {
        players,
        updated_at,
    }))
}

pub async fn get_player(
    State(state): State<AppState>,
    Path(username): Path<String>,
) -> Result<Json<PlayerStats>, StatusCode> {
    let row: Option<PlayerDataRow> = sqlx::query_as(
        r#"
        SELECT username, uuid, global_data, playtime, online, server, updated_at
        FROM player_data
        WHERE lower(username) = lower($1)
          AND is_current_member = true
        LIMIT 1
        "#,
    )
    .bind(&username)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to query player {username}: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let row = row.ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(row_to_player_stats(row)))
}

pub async fn get_guild(
    State(state): State<AppState>,
) -> Result<Json<GuildDataResponse>, StatusCode> {
    let snapshot: Option<Value> = sqlx::query_scalar(
        r#"
        SELECT guild_data
        FROM guild_snapshot
        ORDER BY updated_at DESC
        LIMIT 1
        "#,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to query guild_snapshot: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let Some(snapshot) = snapshot else {
        return Ok(Json(empty_guild_response()));
    };

    let guild = serde_json::from_value::<GuildDataResponse>(snapshot).map_err(|e| {
        tracing::error!("Failed to deserialize guild snapshot: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(guild))
}

pub async fn get_guild_raid_completions(
    State(state): State<AppState>,
) -> Result<Json<u64>, StatusCode> {
    let total: Option<i64> = sqlx::query_scalar(
        r#"
        SELECT raid_completions
        FROM guild_metrics
        ORDER BY updated_at DESC
        LIMIT 1
        "#,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to query guild_metrics: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(total.unwrap_or(0).max(0) as u64))
}

pub async fn get_scrape_status(State(state): State<AppState>) -> Result<Json<Value>, StatusCode> {
    let status: Option<Value> = sqlx::query_scalar(
        r#"
        SELECT status_json
        FROM scrape_status
        WHERE id = 1
        LIMIT 1
        "#,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to query scrape_status: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(status.unwrap_or_else(|| serde_json::json!({}))))
}

#[cfg(test)]
mod tests {
    use super::parse_global_data;

    #[test]
    fn parse_global_data_supports_camel_and_snake_case() {
        let value = serde_json::json!({
            "wars": 12,
            "totalLevel": 105,
            "killedMobs": 42,
            "chestsFound": 6,
            "completedQuests": 18,
            "dungeons": { "total": 3, "list": { "Decrepit": 2 } },
            "raids": { "total": 4, "list": { "TNA": 4 } },
            "pvp": { "kills": 7, "deaths": 1 }
        });

        let parsed = parse_global_data(&value);
        assert_eq!(parsed.wars, 12);
        assert_eq!(parsed.total_level, 105);
        assert_eq!(parsed.mobs_killed, 42);
        assert_eq!(parsed.chests_found, 6);
        assert_eq!(parsed.quests, 18);
        assert_eq!(parsed.dungeons.total, 3);
        assert_eq!(parsed.raids.total, 4);
        assert_eq!(parsed.pvp.kills, 7);
        assert_eq!(parsed.pvp.deaths, 1);
    }

    #[test]
    fn parse_global_data_defaults_missing_fields_to_zero() {
        let value = serde_json::json!({});
        let parsed = parse_global_data(&value);
        assert_eq!(parsed.wars, 0);
        assert_eq!(parsed.total_level, 0);
        assert_eq!(parsed.mobs_killed, 0);
        assert_eq!(parsed.quests, 0);
    }
}
