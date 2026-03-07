use gloo_net::http::Request;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OfficerConfig {
    #[serde(default)]
    pub officers: HashMap<String, OfficerEntry>,
}

impl OfficerConfig {
    pub fn get_officer(&self, username: &str) -> Option<&OfficerEntry> {
        self.officers.get(username).or_else(|| {
            self.officers
                .iter()
                .find_map(|(key, entry)| key.eq_ignore_ascii_case(username).then_some(entry))
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OfficerEntry {
    pub display_name: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub statement: Option<String>,
    #[serde(default)]
    pub joined_display_override: Option<String>,
    #[serde(default)]
    pub highlight: bool,
    #[serde(default)]
    pub art: Option<String>,
}

pub async fn fetch_officers() -> Result<OfficerConfig, String> {
    let resp = Request::get("/officers.toml")
        .send()
        .await
        .map_err(|e| format!("Failed to fetch officers.toml: {e}"))?;

    if !resp.ok() {
        return Err(format!("officers.toml: HTTP {}", resp.status()));
    }

    let text = resp.text().await.map_err(|e| format!("Read error: {e}"))?;
    toml::from_str(&text).map_err(|e| format!("TOML parse error: {e}"))
}
