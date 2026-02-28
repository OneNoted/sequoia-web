use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Per-player stats served by the API.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlayerStats {
    pub username: String,
    pub uuid: String,
    pub global_data: GlobalData,
    pub playtime: Option<f64>,
    pub online: bool,
    pub server: Option<String>,
    pub updated_at: String,
}

/// Aggregated global stats from Wynncraft's globalData blob.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GlobalData {
    pub wars: u32,
    pub total_level: u32,
    pub mobs_killed: u32,
    pub chests_found: u32,
    pub dungeons: CompletionGroup,
    pub raids: CompletionGroup,
    pub quests: u32,
    pub pvp: PvpStats,
}

/// A group of completions (e.g. dungeons, raids) with a total and per-name breakdown.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CompletionGroup {
    pub total: u32,
    pub list: HashMap<String, u32>,
}

/// PvP kill/death stats.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PvpStats {
    pub kills: u32,
    pub deaths: u32,
}

/// Response from GET /api/players.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlayersResponse {
    pub players: HashMap<String, PlayerStats>,
    pub updated_at: Option<String>,
}
