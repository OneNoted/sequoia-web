pub mod items;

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

// ═══════════════════════════════════════════════════════════════════
// Wiki & Auth types
// ═══════════════════════════════════════════════════════════════════

/// Authenticated user info returned by GET /api/auth/me.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserInfo {
    pub discord_id: String,
    pub username: String,
    pub avatar_url: Option<String>,
    pub can_edit: bool,
}

/// Summary for article listing.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WikiArticleSummary {
    pub id: i32,
    pub slug: String,
    pub title: String,
    pub category: String,
    pub author_name: String,
    pub author_avatar: Option<String>,
    pub updated_at: String,
}

/// Full article detail.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WikiArticleDetail {
    pub id: i32,
    pub slug: String,
    pub title: String,
    pub content: String,
    pub category: String,
    pub author_discord_id: String,
    pub author_name: String,
    pub author_avatar: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// A single revision snapshot.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WikiRevision {
    pub id: i32,
    pub content: String,
    pub editor_name: String,
    pub created_at: String,
}

/// Request body for creating an article.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CreateArticleRequest {
    pub title: String,
    pub content: String,
    pub category: String,
}

/// Request body for updating an article.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UpdateArticleRequest {
    pub title: Option<String>,
    pub content: Option<String>,
    pub category: Option<String>,
}
