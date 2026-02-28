use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use std::collections::HashMap;

use sequoia_home_shared::{
    CompletionGroup, GlobalData, PlayerStats, PlayersResponse, PvpStats,
};

use crate::state::AppState;

/// Row returned from the player_data table.
#[derive(sqlx::FromRow)]
struct PlayerRow {
    username: String,
    uuid: String,
    global_data: serde_json::Value,
    playtime: Option<f32>,
    online: bool,
    server: Option<String>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

fn row_to_stats(row: PlayerRow) -> PlayerStats {
    let gd = parse_global_data(&row.global_data);
    PlayerStats {
        username: row.username,
        uuid: row.uuid,
        global_data: gd,
        playtime: row.playtime.map(|p| p as f64),
        online: row.online,
        server: row.server,
        updated_at: row.updated_at.to_rfc3339(),
    }
}

fn parse_global_data(v: &serde_json::Value) -> GlobalData {
    let wars = v["wars"].as_u64().unwrap_or(0) as u32;
    let total_level = v["totalLevel"].as_u64().unwrap_or(0) as u32;
    let mobs_killed = v["killedMobs"].as_u64().unwrap_or(0) as u32;
    let chests_found = v["chestsFound"].as_u64().unwrap_or(0) as u32;

    let dungeons = parse_completion_group(&v["dungeons"]);
    let raids = parse_completion_group(&v["raids"]);

    let quests = v["completedQuests"].as_u64().unwrap_or(0) as u32;

    let pvp = PvpStats {
        kills: v["pvp"]["kills"].as_u64().unwrap_or(0) as u32,
        deaths: v["pvp"]["deaths"].as_u64().unwrap_or(0) as u32,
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

fn parse_completion_group(v: &serde_json::Value) -> CompletionGroup {
    let total = v["total"].as_u64().unwrap_or(0) as u32;
    let list = v["list"]
        .as_object()
        .map(|obj| {
            obj.iter()
                .filter_map(|(k, val)| val.as_u64().map(|n| (k.clone(), n as u32)))
                .collect()
        })
        .unwrap_or_default();
    CompletionGroup { total, list }
}

pub async fn get_players(
    State(state): State<AppState>,
) -> Result<Json<PlayersResponse>, StatusCode> {
    let rows: Vec<PlayerRow> = sqlx::query_as(
        "SELECT username, uuid, global_data, playtime, online, server, updated_at FROM player_data",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to query player_data: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let updated_at = rows.iter().map(|r| r.updated_at).max().map(|t| t.to_rfc3339());

    let players: HashMap<String, PlayerStats> = rows
        .into_iter()
        .map(|r| {
            let name = r.username.clone();
            (name, row_to_stats(r))
        })
        .collect();

    Ok(Json(PlayersResponse {
        players,
        updated_at,
    }))
}

pub async fn get_player(
    State(state): State<AppState>,
    Path(username): Path<String>,
) -> Result<Json<PlayerStats>, StatusCode> {
    let row: PlayerRow = sqlx::query_as(
        "SELECT username, uuid, global_data, playtime, online, server, updated_at FROM player_data WHERE username = $1",
    )
    .bind(&username)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to query player {username}: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?
    .ok_or(StatusCode::NOT_FOUND)?;

    Ok(Json(row_to_stats(row)))
}
