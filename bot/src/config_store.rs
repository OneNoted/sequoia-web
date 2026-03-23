use std::collections::{HashMap, HashSet};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serenity::all::{ChannelId, GuildId, RoleId};
use sqlx::PgPool;

use crate::managed_profile::{
    AccessPolicy, CommandKey, GuildScope, ManagedCommandConfig, ManagedProfile, MessageVariant,
    ReminderRule, RoleKind,
};

const DEFAULT_WYNN_GUILD_NAME: &str = "Sequoia";
const DEFAULT_SCAN_INTERVAL_SECS: i64 = 3600;
const DEFAULT_FULL_SYNC_INTERVAL_SECS: i64 = 900;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateField {
    MessageBody,
    ThreadIntro,
}

impl TemplateField {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "message_body" => Some(Self::MessageBody),
            "thread_intro" => Some(Self::ThreadIntro),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ProfileUpdate {
    pub wynn_guild_name: Option<String>,
    pub scan_interval_secs: Option<i64>,
    pub full_sync_interval_secs: Option<i64>,
}

#[derive(Clone, Debug, Default)]
pub struct RuleUpdate {
    pub display_name: Option<String>,
    pub offset_minutes: Option<i64>,
    pub destination_channel_id: Option<ChannelId>,
    pub ping_role_id: Option<Option<RoleId>>,
    pub message_variant: Option<MessageVariant>,
    pub create_review_thread: Option<bool>,
}

#[derive(sqlx::FromRow)]
struct ProfileRow {
    id: i64,
    ops_guild_id: i64,
    source_guild_id: i64,
    wynn_guild_name: String,
    enabled: bool,
    scan_interval_secs: i64,
    full_sync_interval_secs: i64,
}

#[derive(sqlx::FromRow)]
struct RoleRow {
    profile_id: i64,
    guild_scope: String,
    role_kind: String,
    role_id: i64,
}

#[derive(sqlx::FromRow)]
struct CommandRow {
    profile_id: i64,
    command_key: String,
    enabled: bool,
    access_policy: String,
    allow_text_aliases: bool,
}

#[derive(sqlx::FromRow)]
struct RuleRow {
    id: i64,
    profile_id: i64,
    rule_key: String,
    display_name: String,
    enabled: bool,
    sort_order: i32,
    offset_minutes: i64,
    destination_channel_id: i64,
    ping_role_id: Option<i64>,
    message_variant: String,
    create_review_thread: bool,
    message_body_template: String,
    thread_intro_template: Option<String>,
}

fn default_command_access_policy(key: CommandKey) -> AccessPolicy {
    match key {
        CommandKey::NotifyReminders => AccessPolicy::Everyone,
        _ => AccessPolicy::ManageGuild,
    }
}

fn default_command_configs() -> HashMap<CommandKey, ManagedCommandConfig> {
    CommandKey::ALL
        .into_iter()
        .map(|key| {
            (
                key,
                ManagedCommandConfig {
                    key,
                    enabled: true,
                    access_policy: default_command_access_policy(key),
                    allow_text_aliases: true,
                },
            )
        })
        .collect()
}

pub fn default_template_for_variant(field: TemplateField, variant: MessageVariant) -> String {
    match (field, variant) {
        (TemplateField::MessageBody, MessageVariant::Reminder) => {
            "{{ping_role_mention}}\nRecruit `{{recruit_name}}` is due for review.\nDiscord: {{discord_user_mention}}\nDays as recruit: {{elapsed_days}}\nJoined: {{joined_at_relative}}\nRaids: {{current_raids}} (since join: {{raids_since_join}})\nWars: {{current_wars}} (since join: {{wars_since_join}})".to_string()
        }
        (TemplateField::MessageBody, MessageVariant::Escalation) => {
            "Recruit `{{recruit_name}}` still needs follow-up.\nDiscord: {{discord_user_mention}}\nDays as recruit: {{elapsed_days}}\nJoined: {{joined_at_relative}}\nReview thread: {{review_link}}".to_string()
        }
        (TemplateField::ThreadIntro, MessageVariant::Reminder) => {
            "Review thread for `{{recruit_name}}`.\nDiscord: {{discord_user_mention}}\nJoined: {{joined_at_full}}".to_string()
        }
        (TemplateField::ThreadIntro, MessageVariant::Escalation) => {
            "Escalation follow-up for `{{recruit_name}}`.\nPrevious review: {{review_link}}".to_string()
        }
    }
}

fn normalize_wynn_guild_name(value: Option<&str>) -> String {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(DEFAULT_WYNN_GUILD_NAME)
        .to_string()
}

fn ensure_min_interval(value: i64, field_name: &str) -> Result<i64> {
    if value < 60 {
        bail!("{field_name} must be at least 60 seconds");
    }
    Ok(value)
}

fn ensure_min_offset_minutes(value: i64) -> Result<i64> {
    if value < 60 {
        bail!("offset_minutes must be at least 60");
    }
    Ok(value)
}

pub async fn ensure_managed_profile_schema(db: &PgPool) -> Result<()> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS bot_profiles (
            id BIGSERIAL PRIMARY KEY,
            ops_guild_id BIGINT NOT NULL UNIQUE,
            source_guild_id BIGINT NOT NULL UNIQUE,
            wynn_guild_name TEXT NOT NULL DEFAULT 'Sequoia',
            enabled BOOLEAN NOT NULL DEFAULT FALSE,
            scan_interval_secs BIGINT NOT NULL DEFAULT 3600 CHECK (scan_interval_secs >= 60),
            full_sync_interval_secs BIGINT NOT NULL DEFAULT 900 CHECK (full_sync_interval_secs >= 60),
            created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
        )
        "#,
    )
    .execute(db)
    .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS bot_profile_roles (
            profile_id BIGINT NOT NULL REFERENCES bot_profiles(id) ON DELETE CASCADE,
            guild_scope TEXT NOT NULL CHECK (guild_scope IN ('source', 'ops')),
            role_kind TEXT NOT NULL CHECK (role_kind IN ('recruit', 'promoted', 'operator', 'subscription')),
            role_id BIGINT NOT NULL,
            sort_order INT NOT NULL DEFAULT 0,
            created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
            PRIMARY KEY (profile_id, guild_scope, role_kind, role_id)
        )
        "#,
    )
    .execute(db)
    .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS bot_profile_commands (
            profile_id BIGINT NOT NULL REFERENCES bot_profiles(id) ON DELETE CASCADE,
            command_key TEXT NOT NULL CHECK (command_key IN (
                'notify-reminders',
                'preview-reminder',
                'check-unhandled',
                'run-check',
                'run-check-here',
                'test-review-thread',
                'player-stats'
            )),
            enabled BOOLEAN NOT NULL DEFAULT TRUE,
            access_policy TEXT NOT NULL CHECK (access_policy IN ('everyone', 'operator_role', 'manage_guild')),
            allow_text_aliases BOOLEAN NOT NULL DEFAULT TRUE,
            created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
            PRIMARY KEY (profile_id, command_key)
        )
        "#,
    )
    .execute(db)
    .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS bot_profile_reminder_rules (
            id BIGSERIAL PRIMARY KEY,
            profile_id BIGINT NOT NULL REFERENCES bot_profiles(id) ON DELETE CASCADE,
            rule_key TEXT NOT NULL,
            display_name TEXT NOT NULL,
            enabled BOOLEAN NOT NULL DEFAULT TRUE,
            sort_order INT NOT NULL DEFAULT 0,
            offset_minutes BIGINT NOT NULL CHECK (offset_minutes >= 60),
            destination_channel_id BIGINT NOT NULL,
            ping_role_id BIGINT,
            message_variant TEXT NOT NULL CHECK (message_variant IN ('reminder', 'escalation')),
            create_review_thread BOOLEAN NOT NULL DEFAULT FALSE,
            message_body_template TEXT NOT NULL,
            thread_intro_template TEXT,
            created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
            UNIQUE (profile_id, rule_key)
        )
        "#,
    )
    .execute(db)
    .await?;

    sqlx::query("ALTER TABLE recruit_alert_events ADD COLUMN IF NOT EXISTS profile_id BIGINT")
        .execute(db)
        .await?;
    sqlx::query("ALTER TABLE recruit_alert_events ADD COLUMN IF NOT EXISTS rule_id BIGINT")
        .execute(db)
        .await?;
    sqlx::query("ALTER TABLE recruit_alert_events ADD COLUMN IF NOT EXISTS rule_key TEXT")
        .execute(db)
        .await?;
    sqlx::query("ALTER TABLE recruit_alert_events ADD COLUMN IF NOT EXISTS rule_offset_minutes BIGINT")
        .execute(db)
        .await?;
    sqlx::query("ALTER TABLE recruit_alert_events ADD COLUMN IF NOT EXISTS message_variant TEXT")
        .execute(db)
        .await?;
    sqlx::query("ALTER TABLE recruit_alert_events ALTER COLUMN threshold_days DROP NOT NULL")
        .execute(db)
        .await?;
    sqlx::query(
        r#"
        DO $$
        DECLARE constraint_name text;
        BEGIN
            FOR constraint_name IN
                SELECT con.conname
                FROM pg_constraint con
                JOIN pg_class rel ON rel.oid = con.conrelid
                JOIN pg_namespace ns ON ns.oid = rel.relnamespace
                WHERE ns.nspname = 'public'
                  AND rel.relname = 'recruit_alert_events'
                  AND con.contype = 'c'
                  AND pg_get_constraintdef(con.oid) ILIKE '%threshold_days%'
            LOOP
                EXECUTE format('ALTER TABLE public.recruit_alert_events DROP CONSTRAINT %I', constraint_name);
            END LOOP;
        END $$;
        "#,
    )
    .execute(db)
    .await?;
    sqlx::query(
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_recruit_alert_events_profile_rule_channel ON recruit_alert_events(profile_id, discord_user_id, cycle_started_at, rule_id, channel_id)",
    )
    .execute(db)
    .await?;

    Ok(())
}

pub async fn load_managed_profiles(db: &PgPool) -> Result<Vec<ManagedProfile>> {
    let profile_rows: Vec<ProfileRow> = sqlx::query_as(
        r#"
        SELECT id, ops_guild_id, source_guild_id, wynn_guild_name, enabled, scan_interval_secs, full_sync_interval_secs
        FROM bot_profiles
        ORDER BY id ASC
        "#,
    )
    .fetch_all(db)
    .await?;

    if profile_rows.is_empty() {
        return Ok(Vec::new());
    }

    let role_rows: Vec<RoleRow> = sqlx::query_as(
        r#"
        SELECT profile_id, guild_scope, role_kind, role_id
        FROM bot_profile_roles
        ORDER BY profile_id ASC, sort_order ASC, role_id ASC
        "#,
    )
    .fetch_all(db)
    .await?;

    let command_rows: Vec<CommandRow> = sqlx::query_as(
        r#"
        SELECT profile_id, command_key, enabled, access_policy, allow_text_aliases
        FROM bot_profile_commands
        ORDER BY profile_id ASC, command_key ASC
        "#,
    )
    .fetch_all(db)
    .await?;

    let rule_rows: Vec<RuleRow> = sqlx::query_as(
        r#"
        SELECT id, profile_id, rule_key, display_name, enabled, sort_order, offset_minutes,
               destination_channel_id, ping_role_id, message_variant, create_review_thread,
               message_body_template, thread_intro_template
        FROM bot_profile_reminder_rules
        ORDER BY profile_id ASC, sort_order ASC, offset_minutes ASC, id ASC
        "#,
    )
    .fetch_all(db)
    .await?;

    let mut roles_by_profile: HashMap<i64, Vec<RoleRow>> = HashMap::new();
    for row in role_rows {
        roles_by_profile.entry(row.profile_id).or_default().push(row);
    }

    let mut commands_by_profile: HashMap<i64, Vec<CommandRow>> = HashMap::new();
    for row in command_rows {
        commands_by_profile.entry(row.profile_id).or_default().push(row);
    }

    let mut rules_by_profile: HashMap<i64, Vec<RuleRow>> = HashMap::new();
    for row in rule_rows {
        rules_by_profile.entry(row.profile_id).or_default().push(row);
    }

    let mut profiles = Vec::with_capacity(profile_rows.len());
    for row in profile_rows {
        let mut recruit_role_ids = HashSet::new();
        let mut promoted_role_ids = HashSet::new();
        let mut operator_role_id = None;
        let mut subscription_role_id = None;

        for role_row in roles_by_profile.remove(&row.id).unwrap_or_default() {
            let role_id = RoleId::new(role_row.role_id as u64);
            match (
                GuildScope::parse(&role_row.guild_scope),
                RoleKind::parse(&role_row.role_kind),
            ) {
                (Some(GuildScope::Source), Some(RoleKind::Recruit)) => {
                    recruit_role_ids.insert(role_id);
                }
                (Some(GuildScope::Source), Some(RoleKind::Promoted)) => {
                    promoted_role_ids.insert(role_id);
                }
                (Some(GuildScope::Ops), Some(RoleKind::Operator)) => {
                    operator_role_id = Some(role_id);
                }
                (Some(GuildScope::Ops), Some(RoleKind::Subscription)) => {
                    subscription_role_id = Some(role_id);
                }
                _ => {}
            }
        }

        let mut commands = default_command_configs();
        for command_row in commands_by_profile.remove(&row.id).unwrap_or_default() {
            let Some(command_key) = CommandKey::parse(&command_row.command_key) else {
                continue;
            };
            let Some(access_policy) = AccessPolicy::parse(&command_row.access_policy) else {
                continue;
            };
            commands.insert(
                command_key,
                ManagedCommandConfig {
                    key: command_key,
                    enabled: command_row.enabled,
                    access_policy,
                    allow_text_aliases: command_row.allow_text_aliases,
                },
            );
        }

        let mut reminder_rules = rules_by_profile
            .remove(&row.id)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|rule_row| {
                let message_variant = MessageVariant::parse(&rule_row.message_variant)?;
                Some(ReminderRule {
                    id: rule_row.id,
                    rule_key: rule_row.rule_key,
                    display_name: rule_row.display_name,
                    enabled: rule_row.enabled,
                    sort_order: rule_row.sort_order,
                    offset_minutes: rule_row.offset_minutes,
                    destination_channel_id: ChannelId::new(rule_row.destination_channel_id as u64),
                    ping_role_id: rule_row.ping_role_id.map(|value| RoleId::new(value as u64)),
                    message_variant,
                    create_review_thread: rule_row.create_review_thread,
                    message_body_template: rule_row.message_body_template,
                    thread_intro_template: rule_row.thread_intro_template,
                })
            })
            .collect::<Vec<_>>();
        reminder_rules.sort_by_key(|rule| (rule.sort_order, rule.offset_minutes, rule.id));

        profiles.push(ManagedProfile {
            id: row.id,
            ops_guild_id: GuildId::new(row.ops_guild_id as u64),
            source_guild_id: GuildId::new(row.source_guild_id as u64),
            wynn_guild_name: row.wynn_guild_name,
            enabled: row.enabled,
            scan_interval: Duration::from_secs(row.scan_interval_secs.max(60) as u64),
            full_sync_interval: Duration::from_secs(row.full_sync_interval_secs.max(60) as u64),
            recruit_role_ids,
            promoted_role_ids,
            operator_role_id,
            subscription_role_id,
            commands,
            reminder_rules,
        });
    }

    Ok(profiles)
}

pub async fn get_profile_for_ops_guild(
    db: &PgPool,
    ops_guild_id: GuildId,
) -> Result<Option<ManagedProfile>> {
    let profiles = load_managed_profiles(db).await?;
    Ok(profiles
        .into_iter()
        .find(|profile| profile.ops_guild_id == ops_guild_id))
}

pub async fn create_profile(
    db: &PgPool,
    ops_guild_id: GuildId,
    source_guild_id: GuildId,
    wynn_guild_name: Option<&str>,
) -> Result<ManagedProfile> {
    let wynn_guild_name = normalize_wynn_guild_name(wynn_guild_name);
    let row: ProfileRow = sqlx::query_as(
        r#"
        INSERT INTO bot_profiles (
            ops_guild_id,
            source_guild_id,
            wynn_guild_name,
            enabled,
            scan_interval_secs,
            full_sync_interval_secs
        )
        VALUES ($1, $2, $3, FALSE, $4, $5)
        RETURNING id, ops_guild_id, source_guild_id, wynn_guild_name, enabled, scan_interval_secs, full_sync_interval_secs
        "#,
    )
    .bind(ops_guild_id.get() as i64)
    .bind(source_guild_id.get() as i64)
    .bind(&wynn_guild_name)
    .bind(DEFAULT_SCAN_INTERVAL_SECS)
    .bind(DEFAULT_FULL_SYNC_INTERVAL_SECS)
    .fetch_one(db)
    .await
    .with_context(|| {
        format!(
            "failed to create bot profile for ops guild {} and source guild {}",
            ops_guild_id, source_guild_id
        )
    })?;

    for (key, cfg) in default_command_configs() {
        sqlx::query(
            r#"
            INSERT INTO bot_profile_commands (
                profile_id,
                command_key,
                enabled,
                access_policy,
                allow_text_aliases
            )
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (profile_id, command_key) DO NOTHING
            "#,
        )
        .bind(row.id)
        .bind(key.as_str())
        .bind(cfg.enabled)
        .bind(cfg.access_policy.as_str())
        .bind(cfg.allow_text_aliases)
        .execute(db)
        .await?;
    }

    get_profile_for_ops_guild(db, ops_guild_id)
        .await?
        .context("profile should exist immediately after creation")
}

pub async fn update_profile(
    db: &PgPool,
    profile_id: i64,
    update: ProfileUpdate,
) -> Result<()> {
    if let Some(value) = update.scan_interval_secs {
        ensure_min_interval(value, "scan_interval_secs")?;
    }
    if let Some(value) = update.full_sync_interval_secs {
        ensure_min_interval(value, "full_sync_interval_secs")?;
    }

    sqlx::query(
        r#"
        UPDATE bot_profiles
        SET wynn_guild_name = COALESCE($2, wynn_guild_name),
            scan_interval_secs = COALESCE($3, scan_interval_secs),
            full_sync_interval_secs = COALESCE($4, full_sync_interval_secs),
            updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(profile_id)
    .bind(update.wynn_guild_name.map(|value| normalize_wynn_guild_name(Some(&value))))
    .bind(update.scan_interval_secs)
    .bind(update.full_sync_interval_secs)
    .execute(db)
    .await?;

    Ok(())
}

pub async fn set_profile_enabled(db: &PgPool, profile_id: i64, enabled: bool) -> Result<()> {
    sqlx::query(
        r#"
        UPDATE bot_profiles
        SET enabled = $2,
            updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(profile_id)
    .bind(enabled)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn upsert_role(
    db: &PgPool,
    profile_id: i64,
    guild_scope: GuildScope,
    role_kind: RoleKind,
    role_id: RoleId,
) -> Result<()> {
    if role_kind.is_source_scoped() != matches!(guild_scope, GuildScope::Source) {
        bail!("role kind {} is not valid for {} scope", role_kind.as_str(), guild_scope.as_str());
    }

    if role_kind.is_singleton_ops_role() {
        sqlx::query(
            r#"
            DELETE FROM bot_profile_roles
            WHERE profile_id = $1
              AND guild_scope = $2
              AND role_kind = $3
            "#,
        )
        .bind(profile_id)
        .bind(guild_scope.as_str())
        .bind(role_kind.as_str())
        .execute(db)
        .await?;
    }

    let sort_order: i32 = sqlx::query_scalar(
        r#"
        SELECT COALESCE(MAX(sort_order) + 1, 0)
        FROM bot_profile_roles
        WHERE profile_id = $1
          AND guild_scope = $2
          AND role_kind = $3
        "#,
    )
    .bind(profile_id)
    .bind(guild_scope.as_str())
    .bind(role_kind.as_str())
    .fetch_one(db)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO bot_profile_roles (profile_id, guild_scope, role_kind, role_id, sort_order)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (profile_id, guild_scope, role_kind, role_id)
        DO UPDATE SET sort_order = EXCLUDED.sort_order
        "#,
    )
    .bind(profile_id)
    .bind(guild_scope.as_str())
    .bind(role_kind.as_str())
    .bind(role_id.get() as i64)
    .bind(sort_order)
    .execute(db)
    .await?;

    Ok(())
}

pub async fn remove_role(
    db: &PgPool,
    profile_id: i64,
    guild_scope: GuildScope,
    role_kind: RoleKind,
    role_id: RoleId,
) -> Result<u64> {
    let result = sqlx::query(
        r#"
        DELETE FROM bot_profile_roles
        WHERE profile_id = $1
          AND guild_scope = $2
          AND role_kind = $3
          AND role_id = $4
        "#,
    )
    .bind(profile_id)
    .bind(guild_scope.as_str())
    .bind(role_kind.as_str())
    .bind(role_id.get() as i64)
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

pub async fn set_command_config(
    db: &PgPool,
    profile_id: i64,
    command_key: CommandKey,
    enabled: Option<bool>,
    access_policy: Option<AccessPolicy>,
    allow_text_aliases: Option<bool>,
) -> Result<()> {
    let current = load_managed_profiles(db)
        .await?
        .into_iter()
        .find(|profile| profile.id == profile_id)
        .context("profile not found when updating command config")?;
    let existing = current
        .command_config(command_key)
        .cloned()
        .context("command config missing")?;

    sqlx::query(
        r#"
        INSERT INTO bot_profile_commands (
            profile_id,
            command_key,
            enabled,
            access_policy,
            allow_text_aliases,
            updated_at
        )
        VALUES ($1, $2, $3, $4, $5, now())
        ON CONFLICT (profile_id, command_key) DO UPDATE SET
            enabled = EXCLUDED.enabled,
            access_policy = EXCLUDED.access_policy,
            allow_text_aliases = EXCLUDED.allow_text_aliases,
            updated_at = now()
        "#,
    )
    .bind(profile_id)
    .bind(command_key.as_str())
    .bind(enabled.unwrap_or(existing.enabled))
    .bind(
        access_policy
            .unwrap_or(existing.access_policy)
            .as_str(),
    )
    .bind(allow_text_aliases.unwrap_or(existing.allow_text_aliases))
    .execute(db)
    .await?;

    Ok(())
}

pub async fn add_rule(
    db: &PgPool,
    profile_id: i64,
    rule_key: &str,
    display_name: &str,
    offset_minutes: i64,
    destination_channel_id: ChannelId,
    ping_role_id: Option<RoleId>,
    message_variant: MessageVariant,
    create_review_thread: bool,
) -> Result<()> {
    ensure_min_offset_minutes(offset_minutes)?;
    let sort_order: i32 = sqlx::query_scalar(
        r#"
        SELECT COALESCE(MAX(sort_order) + 1, 0)
        FROM bot_profile_reminder_rules
        WHERE profile_id = $1
        "#,
    )
    .bind(profile_id)
    .fetch_one(db)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO bot_profile_reminder_rules (
            profile_id,
            rule_key,
            display_name,
            enabled,
            sort_order,
            offset_minutes,
            destination_channel_id,
            ping_role_id,
            message_variant,
            create_review_thread,
            message_body_template,
            thread_intro_template,
            updated_at
        )
        VALUES ($1, $2, $3, TRUE, $4, $5, $6, $7, $8, $9, $10, $11, now())
        "#,
    )
    .bind(profile_id)
    .bind(rule_key)
    .bind(display_name)
    .bind(sort_order)
    .bind(offset_minutes)
    .bind(destination_channel_id.get() as i64)
    .bind(ping_role_id.map(|value| value.get() as i64))
    .bind(message_variant.as_str())
    .bind(create_review_thread)
    .bind(default_template_for_variant(
        TemplateField::MessageBody,
        message_variant,
    ))
    .bind(if create_review_thread {
        Some(default_template_for_variant(
            TemplateField::ThreadIntro,
            message_variant,
        ))
    } else {
        None
    })
    .execute(db)
    .await?;

    Ok(())
}

pub async fn update_rule(
    db: &PgPool,
    profile_id: i64,
    rule_key: &str,
    update: RuleUpdate,
) -> Result<()> {
    if let Some(value) = update.offset_minutes {
        ensure_min_offset_minutes(value)?;
    }

    let existing = get_rule(db, profile_id, rule_key)
        .await?
        .context("rule not found")?;

    let ping_role_id = match update.ping_role_id {
        Some(Some(role_id)) => Some(role_id.get() as i64),
        Some(None) => None,
        None => existing.ping_role_id.map(|value| value.get() as i64),
    };
    let message_variant = update.message_variant.unwrap_or(existing.message_variant);
    let create_review_thread = update
        .create_review_thread
        .unwrap_or(existing.create_review_thread);
    let thread_intro_template = if create_review_thread {
        existing
            .thread_intro_template
            .or_else(|| {
                Some(default_template_for_variant(
                    TemplateField::ThreadIntro,
                    message_variant,
                ))
            })
    } else {
        None
    };

    sqlx::query(
        r#"
        UPDATE bot_profile_reminder_rules
        SET display_name = COALESCE($3, display_name),
            offset_minutes = COALESCE($4, offset_minutes),
            destination_channel_id = COALESCE($5, destination_channel_id),
            ping_role_id = $6,
            message_variant = $7,
            create_review_thread = $8,
            thread_intro_template = $9,
            updated_at = now()
        WHERE profile_id = $1
          AND rule_key = $2
        "#,
    )
    .bind(profile_id)
    .bind(rule_key)
    .bind(update.display_name)
    .bind(update.offset_minutes)
    .bind(update.destination_channel_id.map(|value| value.get() as i64))
    .bind(ping_role_id)
    .bind(message_variant.as_str())
    .bind(create_review_thread)
    .bind(thread_intro_template)
    .execute(db)
    .await?;

    Ok(())
}

pub async fn set_rule_enabled(
    db: &PgPool,
    profile_id: i64,
    rule_key: &str,
    enabled: bool,
) -> Result<()> {
    sqlx::query(
        r#"
        UPDATE bot_profile_reminder_rules
        SET enabled = $3,
            updated_at = now()
        WHERE profile_id = $1
          AND rule_key = $2
        "#,
    )
    .bind(profile_id)
    .bind(rule_key)
    .bind(enabled)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn remove_rule(db: &PgPool, profile_id: i64, rule_key: &str) -> Result<u64> {
    let result = sqlx::query(
        r#"
        DELETE FROM bot_profile_reminder_rules
        WHERE profile_id = $1
          AND rule_key = $2
        "#,
    )
    .bind(profile_id)
    .bind(rule_key)
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

pub async fn move_rule(
    db: &PgPool,
    profile_id: i64,
    rule_key: &str,
    position: i32,
) -> Result<()> {
    let mut rules = list_rules(db, profile_id).await?;
    if rules.is_empty() {
        bail!("no rules found");
    }

    let Some(current_index) = rules
        .iter()
        .position(|rule| rule.rule_key.eq_ignore_ascii_case(rule_key))
    else {
        bail!("rule not found");
    };

    let rule = rules.remove(current_index);
    let target_index = position
        .saturating_sub(1)
        .clamp(0, rules.len() as i32) as usize;
    rules.insert(target_index, rule);

    for (index, rule) in rules.iter().enumerate() {
        sqlx::query(
            r#"
            UPDATE bot_profile_reminder_rules
            SET sort_order = $3,
                updated_at = now()
            WHERE profile_id = $1
              AND rule_key = $2
            "#,
        )
        .bind(profile_id)
        .bind(&rule.rule_key)
        .bind(index as i32)
        .execute(db)
        .await?;
    }

    Ok(())
}

pub async fn get_rule(
    db: &PgPool,
    profile_id: i64,
    rule_key: &str,
) -> Result<Option<ReminderRule>> {
    let rules = list_rules(db, profile_id).await?;
    Ok(rules
        .into_iter()
        .find(|rule| rule.rule_key.eq_ignore_ascii_case(rule_key)))
}

pub async fn list_rules(db: &PgPool, profile_id: i64) -> Result<Vec<ReminderRule>> {
    let mut rules = load_managed_profiles(db)
        .await?
        .into_iter()
        .find(|profile| profile.id == profile_id)
        .map(|profile| profile.reminder_rules)
        .unwrap_or_default();
    rules.sort_by_key(|rule| (rule.sort_order, rule.offset_minutes, rule.id));
    Ok(rules)
}

pub async fn set_rule_template(
    db: &PgPool,
    profile_id: i64,
    rule_key: &str,
    field: TemplateField,
    content: Option<&str>,
) -> Result<()> {
    let existing = get_rule(db, profile_id, rule_key)
        .await?
        .context("rule not found")?;
    match field {
        TemplateField::MessageBody => {
            let template = content
                .map(str::to_string)
                .unwrap_or_else(|| default_template_for_variant(field, existing.message_variant));
            sqlx::query(
                r#"
                UPDATE bot_profile_reminder_rules
                SET message_body_template = $3,
                    updated_at = now()
                WHERE profile_id = $1
                  AND rule_key = $2
                "#,
            )
            .bind(profile_id)
            .bind(rule_key)
            .bind(template)
            .execute(db)
            .await?;
        }
        TemplateField::ThreadIntro => {
            let template = if let Some(content) = content {
                Some(content.to_string())
            } else if existing.create_review_thread {
                Some(default_template_for_variant(field, existing.message_variant))
            } else {
                None
            };

            sqlx::query(
                r#"
                UPDATE bot_profile_reminder_rules
                SET thread_intro_template = $3,
                    updated_at = now()
                WHERE profile_id = $1
                  AND rule_key = $2
                "#,
            )
            .bind(profile_id)
            .bind(rule_key)
            .bind(template)
            .execute(db)
            .await?;
        }
    }

    Ok(())
}

pub fn validate_profile_locally(profile: &ManagedProfile) -> Vec<String> {
    let mut errors = Vec::new();
    if !profile.has_required_roles() {
        if profile.recruit_role_ids.is_empty() {
            errors.push("At least one source recruit role is required.".to_string());
        }
        if profile.promoted_role_ids.is_empty() {
            errors.push("At least one source promoted role is required.".to_string());
        }
    }
    if !profile.enabled_rules().any(|_| true) {
        errors.push("At least one enabled reminder rule is required.".to_string());
    }

    for rule in &profile.reminder_rules {
        if rule.offset_minutes < 60 {
            errors.push(format!("Rule `{}` must be at least 60 minutes.", rule.rule_key));
        }
    }

    errors
}
