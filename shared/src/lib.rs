use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CompletionGroup {
    pub total: u32,
    pub list: HashMap<String, u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PvpStats {
    pub kills: u32,
    pub deaths: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlayersResponse {
    pub players: HashMap<String, PlayerStats>,
    pub updated_at: Option<String>,
}
