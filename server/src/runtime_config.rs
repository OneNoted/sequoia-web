use axum::http::StatusCode;

use sequoia_home_shared::{
    DiscordRuntimeConfig, DiscordRuntimeConfigSource, ReplaceDiscordRuntimeConfigRequest,
};

use crate::state::AppState;

#[derive(Clone, Debug)]
pub struct DiscordRuntimeConfigFallback {
    pub guild_id: String,
    pub editor_role_ids: Vec<String>,
    pub guides_channel_ids: Vec<String>,
    pub audit_channel_id: Option<String>,
}

impl DiscordRuntimeConfigFallback {
    pub fn into_runtime_config(self) -> DiscordRuntimeConfig {
        DiscordRuntimeConfig {
            guild_id: self.guild_id,
            editor_role_ids: self.editor_role_ids,
            guides_channel_ids: self.guides_channel_ids,
            audit_channel_id: self.audit_channel_id,
        }
    }
}

#[derive(sqlx::FromRow)]
struct RuntimeConfigRow {
    guild_id: String,
    editor_role_ids: serde_json::Value,
    guides_channel_ids: serde_json::Value,
    audit_channel_id: Option<String>,
}

pub async fn get_effective_runtime_config(
    state: &AppState,
) -> Result<(DiscordRuntimeConfig, DiscordRuntimeConfigSource), StatusCode> {
    let guild_id = state.runtime_config_fallback.guild_id.clone();
    if guild_id.is_empty() {
        return Ok((
            state.runtime_config_fallback.clone().into_runtime_config(),
            DiscordRuntimeConfigSource::Environment,
        ));
    }

    let row = sqlx::query_as::<_, RuntimeConfigRow>(
        "SELECT guild_id, editor_role_ids, guides_channel_ids, audit_channel_id
         FROM discord_runtime_config
         WHERE guild_id = $1",
    )
    .bind(&guild_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to load Discord runtime config: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    match row {
        Some(row) => Ok((
            row.into_runtime_config()?,
            DiscordRuntimeConfigSource::Database,
        )),
        None => Ok((
            state.runtime_config_fallback.clone().into_runtime_config(),
            DiscordRuntimeConfigSource::Environment,
        )),
    }
}

pub async fn replace_runtime_config(
    state: &AppState,
    body: &ReplaceDiscordRuntimeConfigRequest,
) -> Result<DiscordRuntimeConfig, StatusCode> {
    let guild_id = state.runtime_config_fallback.guild_id.trim();
    if guild_id.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }

    let editor_role_ids = serde_json::to_value(&body.editor_role_ids).map_err(|e| {
        tracing::error!("Failed to encode editor role IDs: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    let guides_channel_ids = serde_json::to_value(&body.guides_channel_ids).map_err(|e| {
        tracing::error!("Failed to encode guides channel IDs: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let row = sqlx::query_as::<_, RuntimeConfigRow>(
        "INSERT INTO discord_runtime_config
            (guild_id, editor_role_ids, guides_channel_ids, audit_channel_id)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (guild_id) DO UPDATE SET
            editor_role_ids = EXCLUDED.editor_role_ids,
            guides_channel_ids = EXCLUDED.guides_channel_ids,
            audit_channel_id = EXCLUDED.audit_channel_id,
            updated_at = now()
         RETURNING guild_id, editor_role_ids, guides_channel_ids, audit_channel_id",
    )
    .bind(guild_id)
    .bind(editor_role_ids)
    .bind(guides_channel_ids)
    .bind(&body.audit_channel_id)
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to replace Discord runtime config: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    row.into_runtime_config()
}

impl RuntimeConfigRow {
    fn into_runtime_config(self) -> Result<DiscordRuntimeConfig, StatusCode> {
        let editor_role_ids = decode_string_vec(self.editor_role_ids)?;
        let guides_channel_ids = decode_string_vec(self.guides_channel_ids)?;

        Ok(DiscordRuntimeConfig {
            guild_id: self.guild_id,
            editor_role_ids,
            guides_channel_ids,
            audit_channel_id: self.audit_channel_id,
        })
    }
}

fn decode_string_vec(value: serde_json::Value) -> Result<Vec<String>, StatusCode> {
    serde_json::from_value(value).map_err(|e| {
        tracing::error!("Failed to decode Discord runtime config array: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_into_runtime_config_preserves_values() {
        let fallback = DiscordRuntimeConfigFallback {
            guild_id: "guild-1".to_string(),
            editor_role_ids: vec!["role-1".to_string()],
            guides_channel_ids: vec!["chan-1".to_string()],
            audit_channel_id: Some("audit-1".to_string()),
        };

        let runtime = fallback.into_runtime_config();
        assert_eq!(runtime.guild_id, "guild-1");
        assert_eq!(runtime.editor_role_ids, vec!["role-1"]);
        assert_eq!(runtime.guides_channel_ids, vec!["chan-1"]);
        assert_eq!(runtime.audit_channel_id.as_deref(), Some("audit-1"));
    }

    #[test]
    fn row_decode_handles_empty_arrays() {
        let row = RuntimeConfigRow {
            guild_id: "guild-1".to_string(),
            editor_role_ids: serde_json::json!([]),
            guides_channel_ids: serde_json::json!([]),
            audit_channel_id: None,
        };

        let runtime = row.into_runtime_config().expect("runtime config");
        assert!(runtime.editor_role_ids.is_empty());
        assert!(runtime.guides_channel_ids.is_empty());
        assert!(runtime.audit_channel_id.is_none());
    }
}
