use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildData {
    pub uuid: String,
    pub name: String,
    pub prefix: String,
    pub level: u32,
    pub xp_percent: u32,
    pub territories: u32,
    pub wars: u64,
    pub created: String,
    pub members: GuildMembers,
    pub online: u32,
    pub banner: Option<GuildBanner>,
    pub season_ranks: Option<HashMap<String, SeasonRank>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GuildMembers {
    pub total: u32,
    #[serde(default)]
    pub owner: HashMap<String, MemberEntry>,
    #[serde(default)]
    pub chief: HashMap<String, MemberEntry>,
    #[serde(default)]
    pub strategist: HashMap<String, MemberEntry>,
    #[serde(default)]
    pub captain: HashMap<String, MemberEntry>,
    #[serde(default)]
    pub recruiter: HashMap<String, MemberEntry>,
    #[serde(default)]
    pub recruit: HashMap<String, MemberEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberEntry {
    pub uuid: String,
    pub online: bool,
    pub server: Option<String>,
    pub contributed: i64,
    pub contribution_rank: u32,
    pub joined: String,
    #[serde(default)]
    pub guild_raids: Option<GuildRaids>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GuildRaids {
    pub total: u32,
    #[serde(default)]
    pub list: HashMap<String, u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildBanner {
    pub base: String,
    pub tier: u32,
    pub structure: String,
    #[serde(default)]
    pub layers: Vec<BannerLayer>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BannerLayer {
    pub colour: String,
    pub pattern: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonRank {
    pub rating: i64,
    pub final_territories: u32,
}
