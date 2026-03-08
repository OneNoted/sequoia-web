mod activity_chart;
mod legacy_commands;

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::env;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

use anyhow::{Context, Result};
use regex::Regex;
use reqwest::Client as HttpClient;
use serde::Deserialize;
use serenity::all::{
    AutoArchiveDuration, ButtonStyle, ChannelId, CommandInteraction, CommandOptionType,
    ComponentInteraction, CreateActionRow, CreateAllowedMentions, CreateAttachment, CreateButton,
    CreateCommand, CreateCommandOption, CreateEmbed, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, CreateThread, EditInteractionResponse,
    EditMessage, EventHandler, GatewayIntents, GuildId, GuildMemberUpdateEvent, Interaction,
    Member, Message, Ready, RoleId, User, UserId,
};
use serenity::async_trait;
use serenity::prelude::{Client, Context as DiscordContext};
use sqlx::PgPool;

const HOURS_BEFORE_WARNING: i64 = 96;
const HOURS_BEFORE_ESCALATION: i64 = 168;
const ADVISORY_LOCK_KEY: i64 = 913_221_004;
const WYNNCRAFT_API: &str = "https://api.wynncraft.com/v3";
const DEFAULT_WYNN_GUILD_NAME: &str = "Sequoia";
const NOTIFY_ROLE_COMMAND_PRIMARY: &str = "!notify-reminders";
const NOTIFY_ROLE_COMMAND_ALIAS: &str = "!notify-role";
const PREVIEW_COMMAND_PRIMARY: &str = "!preview-reminder";
const PREVIEW_COMMAND_ALIAS: &str = "!preview-alert";
const UNHANDLED_COMMAND_PRIMARY: &str = "!check-unhandled";
const UNHANDLED_COMMAND_ALIAS: &str = "!unhandled-recruits";
const RUN_CHECK_COMMAND_PRIMARY: &str = "!run-check";
const RUN_CHECK_COMMAND_ALIAS: &str = "!check-now";
const RUN_CHECK_HERE_COMMAND_PRIMARY: &str = "!run-check-here";
const RUN_CHECK_HERE_COMMAND_ALIAS: &str = "!check-here";
const TEST_REVIEW_THREAD_COMMAND_PRIMARY: &str = "!test-review-thread";
const TEST_REVIEW_THREAD_COMMAND_ALIAS: &str = "!test-thread";
const PLAYER_STATS_COMMAND_PRIMARY: &str = "!player-stats";
const PLAYER_STATS_COMMAND_ALIAS: &str = "!stats";
const PLAYER_STATS_COMPONENT_PREFIX: &str = "player-stats-page";
const SLASH_NOTIFY_REMINDERS: &str = "notify-reminders";
const SLASH_PREVIEW_REMINDER: &str = "preview-reminder";
const SLASH_CHECK_UNHANDLED: &str = "check-unhandled";
const SLASH_RUN_CHECK: &str = "run-check";
const SLASH_RUN_CHECK_HERE: &str = "run-check-here";
const SLASH_TEST_REVIEW_THREAD: &str = "test-review-thread";
const SLASH_PLAYER_STATS: &str = "player-stats";
const SLASH_OPTION_MODE: &str = "mode";
const SLASH_OPTION_DAY: &str = "day";
const SLASH_OPTION_TARGET: &str = "target";
const SLASH_OPTION_USERNAME: &str = "username";
const SLASH_OPTION_PAGE: &str = "page";
const MIN_UNHANDLED_DAY: i32 = 1;
const MAX_UNHANDLED_DAY: i32 = 365;
const MIN_MINECRAFT_USERNAME_LEN: usize = 3;
const MAX_MINECRAFT_USERNAME_LEN: usize = 16;

#[derive(Clone)]
struct MonitorConfig {
    token: String,
    source_guild_id: GuildId,
    recruit_role_id: RoleId,
    promoted_role_ids: HashSet<RoleId>,
    wynn_guild_name: String,
    warning_channel_id: Option<ChannelId>,
    escalation_channel_id: Option<ChannelId>,
    reminder_notify_role_id: Option<RoleId>,
    command_role_id: Option<RoleId>,
    scan_interval: Duration,
    full_sync_interval: Duration,
}

impl MonitorConfig {
    fn from_env() -> Result<Self> {
        let token = env::var("DISCORD_BOT_TOKEN").context("DISCORD_BOT_TOKEN is required")?;
        let source_guild_id = parse_required_id::<GuildId>("DISCORD_SOURCE_GUILD_ID")?;
        let recruit_role_id = parse_required_id::<RoleId>("DISCORD_RECRUIT_ROLE_ID")?;
        let promoted_role_ids = parse_id_set::<RoleId>(&env::var("DISCORD_PROMOTED_ROLE_IDS")?)?;
        if promoted_role_ids.is_empty() {
            anyhow::bail!("DISCORD_PROMOTED_ROLE_IDS is required and must not be empty");
        }
        let wynn_guild_name = env::var("WYNN_GUILD_NAME")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| DEFAULT_WYNN_GUILD_NAME.to_string());

        let warning_channel_id = parse_optional_id::<ChannelId>("DISCORD_WARNING_CHANNEL_ID")?;
        let escalation_channel_id =
            parse_optional_id::<ChannelId>("DISCORD_ESCALATION_CHANNEL_ID")?;
        let reminder_notify_role_id =
            parse_optional_id::<RoleId>("DISCORD_REMINDER_NOTIFY_ROLE_ID")?;
        let command_role_id = parse_optional_id::<RoleId>("DISCORD_COMMAND_ROLE_ID")?;

        let scan_interval_secs = env::var("RECRUIT_SCAN_INTERVAL_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(3600);
        let full_sync_interval_secs = env::var("RECRUIT_FULL_SYNC_INTERVAL_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(900);

        let cfg = Self {
            token,
            source_guild_id,
            recruit_role_id,
            promoted_role_ids,
            wynn_guild_name,
            warning_channel_id,
            escalation_channel_id,
            reminder_notify_role_id,
            command_role_id,
            scan_interval: Duration::from_secs(scan_interval_secs.max(60)),
            full_sync_interval: Duration::from_secs(full_sync_interval_secs.max(60)),
        };
        cfg.validate_destinations()?;
        Ok(cfg)
    }

    fn day_channel_for_threshold(&self, threshold_days: i32) -> Option<ChannelId> {
        match threshold_days {
            4 => self.warning_channel_id.or(self.escalation_channel_id),
            7 => self.escalation_channel_id.or(self.warning_channel_id),
            _ => None,
        }
    }

    fn resolve_alert_destinations(&self, threshold_days: i32) -> Vec<ChannelId> {
        self.day_channel_for_threshold(threshold_days)
            .into_iter()
            .collect()
    }

    fn validate_destinations(&self) -> Result<()> {
        if self.warning_channel_id.is_none() && self.escalation_channel_id.is_none() {
            anyhow::bail!(
                "No alert destination configured. Set DISCORD_WARNING_CHANNEL_ID and/or DISCORD_ESCALATION_CHANNEL_ID."
            );
        }
        Ok(())
    }
}

#[derive(Clone)]
struct MonitorState {
    cfg: MonitorConfig,
    db: PgPool,
    activity_db: PgPool,
    http: HttpClient,
}

struct MonitorHandler {
    state: Arc<MonitorState>,
    tasks_started: Arc<AtomicBool>,
}

#[async_trait]
impl EventHandler for MonitorHandler {
    async fn ready(&self, ctx: DiscordContext, ready: Ready) {
        tracing::info!("Connected as {}", ready.user.tag());

        if let Err(e) = register_guild_slash_commands(&ctx, &self.state.cfg).await {
            tracing::error!("Failed to register slash commands: {e}");
        }

        if self.tasks_started.swap(true, Ordering::SeqCst) {
            return;
        }

        let state_for_sync = self.state.clone();
        let http_for_sync = ctx.http.clone();
        tokio::spawn(async move {
            loop {
                if let Err(e) = full_sync_members(&http_for_sync, &state_for_sync).await {
                    tracing::error!("Recruit full sync failed: {e}");
                }
                tokio::time::sleep(state_for_sync.cfg.full_sync_interval).await;
            }
        });

        let state_for_scan = self.state.clone();
        let http_for_scan = ctx.http.clone();
        tokio::spawn(async move {
            loop {
                if let Err(e) = scan_and_send_alerts(&http_for_scan, &state_for_scan).await {
                    tracing::error!("Recruit alert scan failed: {e}");
                }
                tokio::time::sleep(state_for_scan.cfg.scan_interval).await;
            }
        });
    }

    async fn guild_member_addition(&self, _ctx: DiscordContext, new_member: Member) {
        if new_member.guild_id != self.state.cfg.source_guild_id {
            return;
        }

        let display_name = preferred_display_name(&new_member);
        if let Err(e) = upsert_member_state(
            &self.state.db,
            &self.state.cfg,
            new_member.user.id,
            &new_member.roles,
            None,
            None,
            None,
            Some(display_name.as_str()),
            chrono::Utc::now(),
        )
        .await
        {
            tracing::warn!("Failed to process guild_member_addition: {e}");
        }
    }

    async fn guild_member_update(
        &self,
        _ctx: DiscordContext,
        _old_if_available: Option<Member>,
        _new: Option<Member>,
        event: GuildMemberUpdateEvent,
    ) {
        if event.guild_id != self.state.cfg.source_guild_id {
            return;
        }

        let display_name = preferred_display_name_from_update(&event);
        if let Err(e) = upsert_member_state(
            &self.state.db,
            &self.state.cfg,
            event.user.id,
            &event.roles,
            None,
            None,
            None,
            Some(display_name.as_str()),
            chrono::Utc::now(),
        )
        .await
        {
            tracing::warn!("Failed to process guild_member_update: {e}");
        }
    }

    async fn guild_member_removal(
        &self,
        _ctx: DiscordContext,
        guild_id: GuildId,
        user: User,
        _member_data_if_available: Option<Member>,
    ) {
        if guild_id != self.state.cfg.source_guild_id {
            return;
        }

        if let Err(e) =
            mark_member_left(&self.state.db, guild_id, user.id, chrono::Utc::now()).await
        {
            tracing::warn!("Failed to process guild_member_removal: {e}");
        }
    }

    async fn interaction_create(&self, ctx: DiscordContext, interaction: Interaction) {
        match interaction {
            Interaction::Command(command) => {
                if let Err(e) = handle_slash_command(&ctx, &self.state, &command).await {
                    tracing::warn!("Failed to process slash command {}: {e}", command.data.name);
                }
            }
            Interaction::Component(component) => {
                if let Err(e) = handle_component_interaction(&ctx, &self.state, &component).await
                {
                    tracing::warn!(
                        "Failed to process component interaction {}: {e}",
                        component.data.custom_id
                    );
                }
            }
            _ => {}
        }
    }

    async fn message(&self, ctx: DiscordContext, msg: Message) {
        let preview_handled = match handle_preview_alert_command(&ctx, &self.state, &msg).await {
            Ok(handled) => handled,
            Err(e) => {
                tracing::warn!("Failed to process preview alert command: {e}");
                false
            }
        };
        if preview_handled {
            return;
        }

        let unhandled_handled =
            match handle_unhandled_recruits_command(&ctx, &self.state, &msg).await {
                Ok(handled) => handled,
                Err(e) => {
                    tracing::warn!("Failed to process unhandled recruits command: {e}");
                    false
                }
            };
        if unhandled_handled {
            return;
        }

        let run_check_handled = match handle_run_check_command(&ctx, &self.state, &msg).await {
            Ok(handled) => handled,
            Err(e) => {
                tracing::warn!("Failed to process run check command: {e}");
                false
            }
        };
        if run_check_handled {
            return;
        }

        let run_check_here_handled =
            match handle_run_check_here_command(&ctx, &self.state, &msg).await {
                Ok(handled) => handled,
                Err(e) => {
                    tracing::warn!("Failed to process run check here command: {e}");
                    false
                }
            };
        if run_check_here_handled {
            return;
        }

        let test_review_thread_handled =
            match handle_test_review_thread_command(&ctx, &self.state, &msg).await {
                Ok(handled) => handled,
                Err(e) => {
                    tracing::warn!("Failed to process test review thread command: {e}");
                    false
                }
            };
        if test_review_thread_handled {
            return;
        }

        let player_stats_handled = match handle_player_stats_command(&ctx, &self.state, &msg).await
        {
            Ok(handled) => handled,
            Err(e) => {
                tracing::warn!("Failed to process player stats command: {e}");
                false
            }
        };
        if player_stats_handled {
            return;
        }

        if let Err(e) = handle_notification_role_command(&ctx, &self.state, &msg).await {
            tracing::warn!("Failed to process notification role command: {e}");
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    if legacy_mode_enabled() {
        return legacy_commands::run().await;
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "sequoia_discord_bot=info,serenity=info".into()),
        )
        .init();

    let cfg = MonitorConfig::from_env()?;
    let database_url = env::var("BOT_DATABASE_URL")
        .or_else(|_| env::var("APP_DATABASE_URL"))
        .context("BOT_DATABASE_URL (or APP_DATABASE_URL) is required")?;
    let activity_database_url = env::var("BOT_ACTIVITY_DATABASE_URL")
        .or_else(|_| env::var("ACTIVITY_DATABASE_URL"))
        .or_else(|_| env::var("SEQUOIA_BACKEND_DATABASE_URL"))
        .unwrap_or_else(|_| database_url.clone());

    let db = PgPool::connect(&database_url)
        .await
        .context("Failed to connect to monitor database")?;
    let activity_db = if activity_database_url == database_url {
        db.clone()
    } else {
        PgPool::connect(&activity_database_url)
            .await
            .context("Failed to connect to activity database")?
    };
    ensure_monitor_schema(&db).await?;
    if let Err(e) =
        hydrate_missing_raid_baselines(&db, &activity_db, cfg.source_guild_id.get() as i64).await
    {
        tracing::warn!("Initial raid baseline hydration failed: {e}");
    }

    let state = Arc::new(MonitorState {
        cfg: cfg.clone(),
        db,
        activity_db,
        http: HttpClient::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .context("Failed to build HTTP client")?,
    });

    let intents = GatewayIntents::GUILDS | GatewayIntents::GUILD_MEMBERS;

    let mut client = Client::builder(cfg.token, intents)
        .event_handler(MonitorHandler {
            state,
            tasks_started: Arc::new(AtomicBool::new(false)),
        })
        .await
        .context("Failed to create Discord client")?;

    client.start().await.context("Discord client failed")
}

fn legacy_mode_enabled() -> bool {
    env::var("BOT_ENABLE_LEGACY_COMMANDS")
        .ok()
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("yes"))
        .unwrap_or(false)
}

fn parse_required_id<T>(key: &str) -> Result<T>
where
    T: From<u64>,
{
    let raw = env::var(key).with_context(|| format!("{key} is required"))?;
    let parsed: u64 = raw
        .trim()
        .parse()
        .with_context(|| format!("{key} must be a numeric Discord snowflake"))?;
    Ok(T::from(parsed))
}

fn parse_optional_id<T>(key: &str) -> Result<Option<T>>
where
    T: From<u64>,
{
    let Some(raw) = env::var(key).ok() else {
        return Ok(None);
    };

    let trimmed = raw.trim();
    let lowered = trimmed.to_ascii_lowercase();
    if trimmed.is_empty()
        || matches!(
            lowered.as_str(),
            "0" | "false" | "off" | "none" | "disabled"
        )
    {
        return Ok(None);
    }

    let parsed: u64 = trimmed
        .parse()
        .with_context(|| format!("{key} must be a numeric Discord snowflake"))?;
    Ok(Some(T::from(parsed)))
}

fn parse_id_set<T>(raw: &str) -> Result<HashSet<T>>
where
    T: From<u64> + Eq + std::hash::Hash,
{
    raw.split(',')
        .filter(|s| !s.trim().is_empty())
        .map(|id| {
            let parsed: u64 = id
                .trim()
                .parse()
                .with_context(|| format!("Invalid numeric ID: {}", id.trim()))?;
            Ok(T::from(parsed))
        })
        .collect()
}

fn build_monitor_slash_commands() -> Vec<CreateCommand> {
    vec![
        CreateCommand::new(SLASH_NOTIFY_REMINDERS)
            .description("Subscribe/unsubscribe to reminder notifications")
            .dm_permission(false)
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    SLASH_OPTION_MODE,
                    "Action: toggle, on, off, or status",
                )
                .required(false)
                .add_string_choice("Toggle", "toggle")
                .add_string_choice("On", "on")
                .add_string_choice("Off", "off")
                .add_string_choice("Status", "status"),
            ),
        CreateCommand::new(SLASH_PREVIEW_REMINDER)
            .description("Send a preview of the recruit reminder embed")
            .dm_permission(false)
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::Integer,
                    SLASH_OPTION_DAY,
                    "Preview Day 4 warning or Day 7 escalation",
                )
                .required(false)
                .add_int_choice("Day 4", 4)
                .add_int_choice("Day 7", 7),
            ),
        CreateCommand::new(SLASH_CHECK_UNHANDLED)
            .description("List unhandled recruits at/above a custom day threshold")
            .dm_permission(false)
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::Integer,
                    SLASH_OPTION_DAY,
                    "Threshold day to check (1-365, default 4)",
                )
                .required(false)
                .min_int_value(MIN_UNHANDLED_DAY as u64)
                .max_int_value(MAX_UNHANDLED_DAY as u64),
            ),
        CreateCommand::new(SLASH_RUN_CHECK)
            .description("Run recruit full sync and alert scan immediately")
            .dm_permission(false),
        CreateCommand::new(SLASH_RUN_CHECK_HERE)
            .description("Run recruit check and post due alert previews in this channel")
            .dm_permission(false),
        CreateCommand::new(SLASH_TEST_REVIEW_THREAD)
            .description("Create a real Day 4 test reminder thread for a tracked recruit")
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    SLASH_OPTION_TARGET,
                    "Tracked recruit Wynn username or Discord user ID",
                )
                .required(true),
            )
            .dm_permission(false),
        CreateCommand::new(SLASH_PLAYER_STATS)
            .description("Render paged history charts for a player's tracked stats")
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    SLASH_OPTION_USERNAME,
                    "Wynn username to chart",
                )
                .required(true),
            )
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::Integer,
                    SLASH_OPTION_PAGE,
                    "Page number to render",
                )
                .required(false)
                .min_int_value(1)
                .max_int_value(activity_chart::PLAYER_STATS_PAGE_COUNT as u64),
            )
            .dm_permission(false),
    ]
}

async fn register_guild_slash_commands(ctx: &DiscordContext, cfg: &MonitorConfig) -> Result<()> {
    let mut guild_ids = HashSet::new();
    guild_ids.insert(cfg.source_guild_id);

    for channel_id in [cfg.warning_channel_id, cfg.escalation_channel_id]
        .into_iter()
        .flatten()
    {
        if let Ok(channel) = channel_id.to_channel(&ctx.http).await {
            if let serenity::all::Channel::Guild(guild_channel) = channel {
                guild_ids.insert(guild_channel.guild_id);
            }
        }
    }

    let commands = build_monitor_slash_commands();
    for guild_id in guild_ids {
        guild_id
            .set_commands(&ctx.http, commands.clone())
            .await
            .with_context(|| format!("failed to register slash commands for guild {guild_id}"))?;
    }

    Ok(())
}

fn slash_option_string<'a>(command: &'a CommandInteraction, option_name: &str) -> Option<&'a str> {
    command.data.options().into_iter().find_map(|option| {
        if option.name != option_name {
            return None;
        }

        match option.value {
            serenity::all::ResolvedValue::String(value) => Some(value),
            _ => None,
        }
    })
}

fn slash_option_integer(command: &CommandInteraction, option_name: &str) -> Option<i64> {
    command.data.options().into_iter().find_map(|option| {
        if option.name != option_name {
            return None;
        }

        match option.value {
            serenity::all::ResolvedValue::Integer(value) => Some(value),
            _ => None,
        }
    })
}

fn parse_notify_mode(value: &str) -> Option<NotificationRoleCommandAction> {
    match value.to_ascii_lowercase().as_str() {
        "toggle" => Some(NotificationRoleCommandAction::Toggle),
        "on" | "subscribe" | "enable" => Some(NotificationRoleCommandAction::Subscribe),
        "off" | "unsubscribe" | "disable" => Some(NotificationRoleCommandAction::Unsubscribe),
        "status" => Some(NotificationRoleCommandAction::Status),
        _ => None,
    }
}

async fn respond_slash_text(
    ctx: &DiscordContext,
    command: &CommandInteraction,
    content: impl Into<String>,
    ephemeral: bool,
) -> Result<()> {
    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(content.into())
                    .ephemeral(ephemeral),
            ),
        )
        .await?;
    Ok(())
}

async fn handle_slash_command(
    ctx: &DiscordContext,
    state: &MonitorState,
    command: &CommandInteraction,
) -> Result<()> {
    match command.data.name.as_str() {
        SLASH_NOTIFY_REMINDERS => handle_slash_notify_reminders(ctx, state, command).await,
        SLASH_PREVIEW_REMINDER => handle_slash_preview_reminder(ctx, state, command).await,
        SLASH_CHECK_UNHANDLED => handle_slash_check_unhandled(ctx, state, command).await,
        SLASH_RUN_CHECK => handle_slash_run_check(ctx, state, command).await,
        SLASH_RUN_CHECK_HERE => handle_slash_run_check_here(ctx, state, command).await,
        SLASH_TEST_REVIEW_THREAD => handle_slash_test_review_thread(ctx, state, command).await,
        SLASH_PLAYER_STATS => handle_slash_player_stats(ctx, state, command).await,
        _ => Ok(()),
    }
}

async fn handle_slash_notify_reminders(
    ctx: &DiscordContext,
    state: &MonitorState,
    command: &CommandInteraction,
) -> Result<()> {
    let Some(guild_id) = command.guild_id else {
        return respond_slash_text(
            ctx,
            command,
            "This command can only be used inside a server channel.",
            true,
        )
        .await;
    };

    let Some(role_id) = state.cfg.reminder_notify_role_id else {
        return respond_slash_text(
            ctx,
            command,
            "Reminder role signup is disabled right now (DISCORD_REMINDER_NOTIFY_ROLE_ID is unset).",
            true,
        )
        .await;
    };

    let action = slash_option_string(command, SLASH_OPTION_MODE)
        .and_then(parse_notify_mode)
        .unwrap_or(NotificationRoleCommandAction::Toggle);

    let member = guild_id.member(&ctx.http, command.user.id).await?;
    let has_role = member.roles.contains(&role_id);

    let response = match action {
        NotificationRoleCommandAction::Status => {
            if has_role {
                format!(
                    "You are subscribed to reminder notifications for <@&{}>.",
                    role_id.get()
                )
            } else {
                format!(
                    "You are not subscribed to reminder notifications for <@&{}>.",
                    role_id.get()
                )
            }
        }
        NotificationRoleCommandAction::Subscribe => {
            if has_role {
                format!("You already have <@&{}>.", role_id.get())
            } else {
                match member.add_role(&ctx.http, role_id).await {
                    Ok(_) => format!("Subscribed. You now have <@&{}>.", role_id.get()),
                    Err(e) => {
                        tracing::warn!(
                            "Failed to add reminder notify role {} in guild {}: {}",
                            role_id,
                            guild_id,
                            e
                        );
                        "I couldn't add that role. Check bot role hierarchy and `Manage Roles` permission."
                            .to_string()
                    }
                }
            }
        }
        NotificationRoleCommandAction::Unsubscribe => {
            if !has_role {
                format!("You do not currently have <@&{}>.", role_id.get())
            } else {
                match member.remove_role(&ctx.http, role_id).await {
                    Ok(_) => format!("Unsubscribed. Removed <@&{}>.", role_id.get()),
                    Err(e) => {
                        tracing::warn!(
                            "Failed to remove reminder notify role {} in guild {}: {}",
                            role_id,
                            guild_id,
                            e
                        );
                        "I couldn't remove that role. Check bot role hierarchy and `Manage Roles` permission."
                            .to_string()
                    }
                }
            }
        }
        NotificationRoleCommandAction::Toggle => {
            if has_role {
                match member.remove_role(&ctx.http, role_id).await {
                    Ok(_) => format!("Unsubscribed. Removed <@&{}>.", role_id.get()),
                    Err(e) => {
                        tracing::warn!(
                            "Failed to remove reminder notify role {} in guild {}: {}",
                            role_id,
                            guild_id,
                            e
                        );
                        "I couldn't remove that role. Check bot role hierarchy and `Manage Roles` permission."
                            .to_string()
                    }
                }
            } else {
                match member.add_role(&ctx.http, role_id).await {
                    Ok(_) => format!("Subscribed. You now have <@&{}>.", role_id.get()),
                    Err(e) => {
                        tracing::warn!(
                            "Failed to add reminder notify role {} in guild {}: {}",
                            role_id,
                            guild_id,
                            e
                        );
                        "I couldn't add that role. Check bot role hierarchy and `Manage Roles` permission."
                            .to_string()
                    }
                }
            }
        }
    };

    respond_slash_text(ctx, command, response, true).await
}

async fn handle_slash_preview_reminder(
    ctx: &DiscordContext,
    state: &MonitorState,
    command: &CommandInteraction,
) -> Result<()> {
    let Some(guild_id) = command.guild_id else {
        return respond_slash_text(
            ctx,
            command,
            "This command can only be used inside a server channel.",
            true,
        )
        .await;
    };

    let member = guild_id.member(&ctx.http, command.user.id).await?;
    if !member_has_command_access(&member, state.cfg.command_role_id) {
        let role_hint = state
            .cfg
            .command_role_id
            .map(|role| format!("You need <@&{}> to use this command.", role.get()))
            .unwrap_or_else(|| {
                "You do not have access to this command (DISCORD_COMMAND_ROLE_ID).".to_string()
            });
        return respond_slash_text(ctx, command, role_hint, true).await;
    }

    let preview_kind = match slash_option_integer(command, SLASH_OPTION_DAY).unwrap_or(4) {
        4 => PreviewAlertKind::WarningDay4,
        7 => PreviewAlertKind::EscalationDay7,
        _ => {
            return respond_slash_text(
                ctx,
                command,
                "Invalid day. Use 4 (warning) or 7 (escalation).",
                true,
            )
            .await;
        }
    };

    let preview_name = command
        .user
        .global_name
        .as_deref()
        .unwrap_or(command.user.name.as_str())
        .replace('@', "(at)");
    let cycle_started_at = chrono::Utc::now() - chrono::Duration::days(preview_kind.elapsed_days());
    let preview_user_id = command.user.id.get() as i64;
    let embed = match preview_kind {
        PreviewAlertKind::WarningDay4 => build_day4_alert_embed(
            &preview_name,
            cycle_started_at,
            preview_kind.elapsed_days(),
            None,
            None,
            None,
            None,
            preview_user_id,
        ),
        PreviewAlertKind::EscalationDay7 => build_day7_linkback_embed(
            &preview_name,
            cycle_started_at,
            preview_kind.elapsed_days(),
            preview_user_id,
            "Preview does not create a Day 4 review thread.",
        ),
    };

    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content("_Preview only: no DB write, no role ping._")
                    .embed(embed)
                    .allowed_mentions(
                        CreateAllowedMentions::new()
                            .all_users(false)
                            .all_roles(false)
                            .everyone(false)
                            .replied_user(false),
                    ),
            ),
        )
        .await?;

    Ok(())
}

async fn handle_slash_check_unhandled(
    ctx: &DiscordContext,
    state: &MonitorState,
    command: &CommandInteraction,
) -> Result<()> {
    let Some(guild_id) = command.guild_id else {
        return respond_slash_text(
            ctx,
            command,
            "This command can only be used inside a server channel.",
            true,
        )
        .await;
    };

    let member = guild_id.member(&ctx.http, command.user.id).await?;
    if !member_has_command_access(&member, state.cfg.command_role_id) {
        let role_hint = state
            .cfg
            .command_role_id
            .map(|role| format!("You need <@&{}> to use this command.", role.get()))
            .unwrap_or_else(|| {
                "You do not have access to this command (DISCORD_COMMAND_ROLE_ID).".to_string()
            });
        return respond_slash_text(ctx, command, role_hint, true).await;
    }

    let raw_threshold_days = slash_option_integer(command, SLASH_OPTION_DAY).unwrap_or(4);
    let Ok(threshold_days) = i32::try_from(raw_threshold_days) else {
        return respond_slash_text(
            ctx,
            command,
            format!(
                "Invalid day. Use a value from {} to {}.",
                MIN_UNHANDLED_DAY, MAX_UNHANDLED_DAY
            ),
            true,
        )
        .await;
    };
    if !(MIN_UNHANDLED_DAY..=MAX_UNHANDLED_DAY).contains(&threshold_days) {
        return respond_slash_text(
            ctx,
            command,
            format!(
                "Invalid day. Use a value from {} to {}.",
                MIN_UNHANDLED_DAY, MAX_UNHANDLED_DAY
            ),
            true,
        )
        .await;
    }

    let now = chrono::Utc::now();
    let source_guild_id = state.cfg.source_guild_id.get() as i64;
    let rows: Vec<UnhandledRecruitRow> = sqlx::query_as(
        r#"
        SELECT t.discord_user_id, t.recruit_since, t.wynn_username, t.discord_display_name
        FROM recruit_tracking_state t
        WHERE t.source_guild_id = $1
          AND t.state = 'recruit'
          AND t.recruit_since IS NOT NULL
          AND t.recruit_since <= ($3::timestamptz - ($2::int * interval '1 day'))
          AND NOT EXISTS (
                SELECT 1
                FROM recruit_alert_events e
                WHERE e.source_guild_id = t.source_guild_id
                  AND e.discord_user_id = t.discord_user_id
                  AND e.cycle_started_at = t.recruit_since
                  AND e.threshold_days = $2
          )
        ORDER BY t.recruit_since ASC
        "#,
    )
    .bind(source_guild_id)
    .bind(threshold_days)
    .bind(now)
    .fetch_all(&state.db)
    .await?;

    if rows.is_empty() {
        return respond_slash_text(
            ctx,
            command,
            format!(
                "No unhandled recruits at or above Day {} in the monitored source guild.",
                threshold_days
            ),
            false,
        )
        .await;
    }

    let preview_count = rows.len().min(20);
    let mut lines = Vec::with_capacity(preview_count);
    for row in rows.iter().take(preview_count) {
        let name = row
            .wynn_username
            .as_deref()
            .or(row.discord_display_name.as_deref())
            .map(|v| v.replace('@', "(at)"))
            .unwrap_or_else(|| format!("discord-user-{}", row.discord_user_id));
        let elapsed_days = now.signed_duration_since(row.recruit_since).num_days();
        lines.push(format!(
            "• `{name}` — day `{elapsed_days}` — joined <t:{}:R> — id `{}`",
            row.recruit_since.timestamp(),
            row.discord_user_id
        ));
    }
    if rows.len() > preview_count {
        lines.push(format!("…and {} more.", rows.len() - preview_count));
    }

    let embed = CreateEmbed::new()
        .title(format!(
            "Unhandled Recruits (Day {}+) — Source Guild",
            threshold_days
        ))
        .color(0x5865F2)
        .description(lines.join("\n"))
        .footer(serenity::all::CreateEmbedFooter::new(format!(
            "Count: {} • command: /{} {}",
            rows.len(),
            SLASH_CHECK_UNHANDLED,
            threshold_days
        )));

    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new().embed(embed),
            ),
        )
        .await?;
    Ok(())
}

async fn handle_slash_run_check(
    ctx: &DiscordContext,
    state: &MonitorState,
    command: &CommandInteraction,
) -> Result<()> {
    let Some(guild_id) = command.guild_id else {
        return respond_slash_text(
            ctx,
            command,
            "This command can only be used inside a server channel.",
            true,
        )
        .await;
    };

    let member = guild_id.member(&ctx.http, command.user.id).await?;
    if !member_has_command_access(&member, state.cfg.command_role_id) {
        let role_hint = state
            .cfg
            .command_role_id
            .map(|role| format!("You need <@&{}> to use this command.", role.get()))
            .unwrap_or_else(|| {
                "You do not have access to this command (DISCORD_COMMAND_ROLE_ID).".to_string()
            });
        return respond_slash_text(ctx, command, role_hint, true).await;
    }

    command.defer_ephemeral(&ctx.http).await?;

    if let Err(e) = full_sync_members(&ctx.http, state).await {
        command
            .edit_response(
                &ctx.http,
                EditInteractionResponse::new().content(format!("On-demand sync failed: {e}")),
            )
            .await?;
        return Ok(());
    }

    if let Err(e) = scan_and_send_alerts(&ctx.http, state).await {
        command
            .edit_response(
                &ctx.http,
                EditInteractionResponse::new().content(format!("On-demand alert scan failed: {e}")),
            )
            .await?;
        return Ok(());
    }

    command
        .edit_response(
            &ctx.http,
            EditInteractionResponse::new().content("On-demand recruit check completed."),
        )
        .await?;
    Ok(())
}

async fn handle_slash_run_check_here(
    ctx: &DiscordContext,
    state: &MonitorState,
    command: &CommandInteraction,
) -> Result<()> {
    let Some(guild_id) = command.guild_id else {
        return respond_slash_text(
            ctx,
            command,
            "This command can only be used inside a server channel.",
            true,
        )
        .await;
    };

    let member = guild_id.member(&ctx.http, command.user.id).await?;
    if !member_has_command_access(&member, state.cfg.command_role_id) {
        let role_hint = state
            .cfg
            .command_role_id
            .map(|role| format!("You need <@&{}> to use this command.", role.get()))
            .unwrap_or_else(|| {
                "You do not have access to this command (DISCORD_COMMAND_ROLE_ID).".to_string()
            });
        return respond_slash_text(ctx, command, role_hint, true).await;
    }

    command.defer_ephemeral(&ctx.http).await?;

    if let Err(e) = full_sync_members(&ctx.http, state).await {
        command
            .edit_response(
                &ctx.http,
                EditInteractionResponse::new().content(format!("On-demand sync failed: {e}")),
            )
            .await?;
        return Ok(());
    }

    let sent_count = match run_check_here_preview(&ctx.http, state, command.channel_id).await {
        Ok(count) => count,
        Err(e) => {
            command
                .edit_response(
                    &ctx.http,
                    EditInteractionResponse::new()
                        .content(format!("On-demand check preview failed: {e}")),
                )
                .await?;
            return Ok(());
        }
    };

    command
        .edit_response(
            &ctx.http,
            EditInteractionResponse::new().content(format!(
                "On-demand recruit check completed. Posted {sent_count} due alert preview(s) in this channel."
            )),
        )
        .await?;
    Ok(())
}

async fn handle_slash_test_review_thread(
    ctx: &DiscordContext,
    state: &MonitorState,
    command: &CommandInteraction,
) -> Result<()> {
    let Some(guild_id) = command.guild_id else {
        return respond_slash_text(
            ctx,
            command,
            "This command can only be used inside a server channel.",
            true,
        )
        .await;
    };

    let member = guild_id.member(&ctx.http, command.user.id).await?;
    if !member_has_command_access(&member, state.cfg.command_role_id) {
        let role_hint = state
            .cfg
            .command_role_id
            .map(|role| format!("You need <@&{}> to use this command.", role.get()))
            .unwrap_or_else(|| {
                "You do not have access to this command (DISCORD_COMMAND_ROLE_ID).".to_string()
            });
        return respond_slash_text(ctx, command, role_hint, true).await;
    }

    let Some(target_raw) = slash_option_string(command, SLASH_OPTION_TARGET) else {
        return respond_slash_text(
            ctx,
            command,
            "Missing target. Provide a tracked recruit Wynn username or Discord user ID.",
            true,
        )
        .await;
    };

    command.defer_ephemeral(&ctx.http).await?;

    match create_test_review_thread(
        &ctx.http,
        state,
        command.channel_id,
        &parse_review_thread_test_target(target_raw),
    )
    .await
    {
        Ok(message) => {
            command
                .edit_response(&ctx.http, EditInteractionResponse::new().content(message))
                .await?;
        }
        Err(err) => {
            command
                .edit_response(
                    &ctx.http,
                    EditInteractionResponse::new()
                        .content(format!("Test review thread failed: {err}")),
                )
                .await?;
        }
    }

    Ok(())
}

async fn handle_slash_player_stats(
    ctx: &DiscordContext,
    state: &MonitorState,
    command: &CommandInteraction,
) -> Result<()> {
    let Some(guild_id) = command.guild_id else {
        return respond_slash_text(
            ctx,
            command,
            "This command can only be used inside a server channel.",
            true,
        )
        .await;
    };

    let member = guild_id.member(&ctx.http, command.user.id).await?;
    if !member_has_command_access(&member, state.cfg.command_role_id) {
        let role_hint = state
            .cfg
            .command_role_id
            .map(|role| format!("You need <@&{}> to use this command.", role.get()))
            .unwrap_or_else(|| {
                "You do not have access to this command (DISCORD_COMMAND_ROLE_ID).".to_string()
            });
        return respond_slash_text(ctx, command, role_hint, true).await;
    }

    let Some(username) = slash_option_string(command, SLASH_OPTION_USERNAME) else {
        return respond_slash_text(
            ctx,
            command,
            "Missing username. Provide a Wynn username to chart.",
            true,
        )
        .await;
    };
    if !is_minecraft_username_candidate(username) {
        return respond_slash_text(
            ctx,
            command,
            "Username must be a valid Minecraft/Wynn username.",
            true,
        )
        .await;
    }

    let page = match parse_player_stats_page(
        slash_option_integer(command, SLASH_OPTION_PAGE)
            .map(|value| value.to_string())
            .as_deref(),
    ) {
        Ok(page) => page,
        Err(err) => return respond_slash_text(ctx, command, err.to_string(), true).await,
    };

    command.defer(&ctx.http).await?;

    match render_player_stats_message_payload(state, username, page).await {
        Ok(payload) => {
            command
                .edit_response(&ctx.http, payload.into_edit_interaction_response())
                .await?;
        }
        Err(err) => {
            command
                .edit_response(
                    &ctx.http,
                    EditInteractionResponse::new()
                        .content(format!("Player stats chart failed: {err}")),
                )
                .await?;
        }
    }

    Ok(())
}

async fn handle_component_interaction(
    ctx: &DiscordContext,
    state: &MonitorState,
    component: &ComponentInteraction,
) -> Result<()> {
    let Some(parsed) = parse_player_stats_component_id(&component.data.custom_id) else {
        return Ok(());
    };
    let request = match parsed {
        Ok(request) => request,
        Err(err) => {
            component
                .create_response(
                    &ctx.http,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .content(format!("Player stats chart failed: {err}"))
                            .ephemeral(true),
                    ),
                )
                .await?;
            return Ok(());
        }
    };

    let Some(member) = component.member.as_ref() else {
        component
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("This control can only be used inside a server channel.")
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    };

    if !member_has_command_access(member, state.cfg.command_role_id) {
        let role_hint = state
            .cfg
            .command_role_id
            .map(|role| format!("You need <@&{}> to use this command.", role.get()))
            .unwrap_or_else(|| {
                "You do not have access to this command (DISCORD_COMMAND_ROLE_ID).".to_string()
            });
        component
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content(role_hint)
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }

    match render_player_stats_message_payload(state, &request.username, request.page).await {
        Ok(payload) => {
            component
                .create_response(
                    &ctx.http,
                    CreateInteractionResponse::UpdateMessage(payload.into_interaction_message()),
                )
                .await?;
        }
        Err(err) => {
            component
                .create_response(
                    &ctx.http,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .content(format!("Player stats chart failed: {err}"))
                            .ephemeral(true),
                    ),
                )
                .await?;
        }
    }

    Ok(())
}

async fn ensure_monitor_schema(db: &PgPool) -> Result<()> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS recruit_tracking_state (
            source_guild_id BIGINT NOT NULL,
            discord_user_id BIGINT NOT NULL,
            state TEXT NOT NULL CHECK (state IN ('recruit', 'promoted', 'other', 'left')),
            recruit_since TIMESTAMPTZ,
            wynn_username TEXT,
            wynn_rank TEXT,
            discord_display_name TEXT,
            raid_baseline_total BIGINT,
            raid_baseline_scraped_at TIMESTAMPTZ,
            promoted_at TIMESTAMPTZ,
            promoted_role_id BIGINT,
            last_synced_at TIMESTAMPTZ NOT NULL DEFAULT now(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
            PRIMARY KEY (source_guild_id, discord_user_id)
        )
        "#,
    )
    .execute(db)
    .await?;

    sqlx::query("ALTER TABLE recruit_tracking_state ADD COLUMN IF NOT EXISTS wynn_username TEXT")
        .execute(db)
        .await?;
    sqlx::query("ALTER TABLE recruit_tracking_state ADD COLUMN IF NOT EXISTS wynn_rank TEXT")
        .execute(db)
        .await?;
    sqlx::query(
        "ALTER TABLE recruit_tracking_state ADD COLUMN IF NOT EXISTS discord_display_name TEXT",
    )
    .execute(db)
    .await?;
    sqlx::query(
        "ALTER TABLE recruit_tracking_state ADD COLUMN IF NOT EXISTS raid_baseline_total BIGINT",
    )
    .execute(db)
    .await?;
    sqlx::query(
        "ALTER TABLE recruit_tracking_state ADD COLUMN IF NOT EXISTS raid_baseline_scraped_at TIMESTAMPTZ",
    )
    .execute(db)
    .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS recruit_alert_events (
            id BIGSERIAL PRIMARY KEY,
            source_guild_id BIGINT NOT NULL,
            discord_user_id BIGINT NOT NULL,
            cycle_started_at TIMESTAMPTZ NOT NULL,
            threshold_days INT NOT NULL CHECK (threshold_days IN (4, 7)),
            channel_id BIGINT NOT NULL,
            message_id BIGINT NOT NULL,
            thread_id BIGINT,
            sent_at TIMESTAMPTZ NOT NULL DEFAULT now(),
            UNIQUE (source_guild_id, discord_user_id, cycle_started_at, threshold_days, channel_id)
        )
        "#,
    )
    .execute(db)
    .await?;

    sqlx::query(
        r#"
        DO $$
        DECLARE old_constraint text;
        BEGIN
            SELECT con.conname INTO old_constraint
            FROM pg_constraint con
            JOIN pg_class rel ON rel.oid = con.conrelid
            JOIN pg_namespace ns ON ns.oid = rel.relnamespace
            WHERE ns.nspname = 'public'
              AND rel.relname = 'recruit_alert_events'
              AND con.contype = 'u'
              AND con.conkey = ARRAY[
                  (SELECT attnum FROM pg_attribute WHERE attrelid = rel.oid AND attname = 'source_guild_id'),
                  (SELECT attnum FROM pg_attribute WHERE attrelid = rel.oid AND attname = 'discord_user_id'),
                  (SELECT attnum FROM pg_attribute WHERE attrelid = rel.oid AND attname = 'cycle_started_at'),
                  (SELECT attnum FROM pg_attribute WHERE attrelid = rel.oid AND attname = 'threshold_days')
              ];

            IF old_constraint IS NOT NULL THEN
                EXECUTE format('ALTER TABLE public.recruit_alert_events DROP CONSTRAINT %I', old_constraint);
            END IF;
        END $$;
        "#,
    )
    .execute(db)
    .await?;

    sqlx::query(
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_recruit_alert_events_cycle_threshold_channel ON recruit_alert_events(source_guild_id, discord_user_id, cycle_started_at, threshold_days, channel_id)",
    )
    .execute(db)
    .await?;
    sqlx::query("ALTER TABLE recruit_alert_events ADD COLUMN IF NOT EXISTS thread_id BIGINT")
        .execute(db)
        .await?;

    sqlx::query(
        "CREATE INDEX IF NOT EXISTS idx_recruit_tracking_state_state_since ON recruit_tracking_state(state, recruit_since)",
    )
    .execute(db)
    .await?;

    sqlx::query(
        "CREATE INDEX IF NOT EXISTS idx_recruit_tracking_state_updated_desc ON recruit_tracking_state(source_guild_id, updated_at DESC)",
    )
    .execute(db)
    .await?;

    Ok(())
}

#[derive(Default, Deserialize)]
struct WynnGuildResponse {
    #[serde(default)]
    members: WynnGuildMembers,
}

#[derive(Default, Deserialize)]
struct WynnGuildMembers {
    #[serde(default)]
    owner: HashMap<String, WynnGuildMemberEntry>,
    #[serde(default)]
    chief: HashMap<String, WynnGuildMemberEntry>,
    #[serde(default)]
    strategist: HashMap<String, WynnGuildMemberEntry>,
    #[serde(default)]
    captain: HashMap<String, WynnGuildMemberEntry>,
    #[serde(default)]
    recruiter: HashMap<String, WynnGuildMemberEntry>,
    #[serde(default)]
    recruit: HashMap<String, WynnGuildMemberEntry>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WynnGuildMemberEntry {
    #[serde(default)]
    joined: Option<String>,
}

#[derive(Clone)]
struct WynnMemberJoin {
    username: String,
    joined_at: chrono::DateTime<chrono::Utc>,
    rank: WynnGuildRank,
}

#[derive(Clone, Copy, Debug)]
enum WynnGuildRank {
    Owner,
    Chief,
    Strategist,
    Captain,
    Recruiter,
    Recruit,
}

impl WynnGuildRank {
    fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Chief => "chief",
            Self::Strategist => "strategist",
            Self::Captain => "captain",
            Self::Recruiter => "recruiter",
            Self::Recruit => "recruit",
        }
    }

    fn is_recruit(self) -> bool {
        matches!(self, Self::Recruit)
    }
}

async fn fetch_wynn_member_joins(
    cfg: &MonitorConfig,
    http: &HttpClient,
) -> Result<HashMap<String, WynnMemberJoin>> {
    let url = format!(
        "{WYNNCRAFT_API}/guild/{}?identifier=username",
        cfg.wynn_guild_name
    );
    let guild: WynnGuildResponse = http
        .get(&url)
        .send()
        .await
        .with_context(|| format!("failed to fetch Wynncraft guild payload from {url}"))?
        .error_for_status()
        .with_context(|| format!("Wynncraft guild endpoint returned non-success for {url}"))?
        .json()
        .await
        .context("failed to parse Wynncraft guild payload")?;

    let mut out = HashMap::new();
    for (rank, entries) in [
        (WynnGuildRank::Owner, &guild.members.owner),
        (WynnGuildRank::Chief, &guild.members.chief),
        (WynnGuildRank::Strategist, &guild.members.strategist),
        (WynnGuildRank::Captain, &guild.members.captain),
        (WynnGuildRank::Recruiter, &guild.members.recruiter),
        (WynnGuildRank::Recruit, &guild.members.recruit),
    ] {
        for (username, entry) in entries {
            let Some(joined_raw) = entry.joined.as_deref() else {
                continue;
            };
            let Some(joined_at) = parse_wynn_joined(joined_raw) else {
                continue;
            };
            out.insert(
                username.to_lowercase(),
                WynnMemberJoin {
                    username: username.clone(),
                    joined_at,
                    rank,
                },
            );
        }
    }

    Ok(out)
}

fn parse_wynn_joined(raw: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }

    chrono::DateTime::parse_from_rfc3339(raw)
        .ok()
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .or_else(|| {
            chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%d %H:%M:%S%.f")
                .ok()
                .map(|dt| dt.and_utc())
        })
}

fn normalize_name(value: &str) -> String {
    value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

fn is_minecraft_username_candidate(value: &str) -> bool {
    let trimmed = value.trim();
    let len = trimmed.len();
    (MIN_MINECRAFT_USERNAME_LEN..=MAX_MINECRAFT_USERNAME_LEN).contains(&len)
        && trimmed
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn username_token_regex() -> &'static Regex {
    static USERNAME_TOKEN_RE: OnceLock<Regex> = OnceLock::new();
    USERNAME_TOKEN_RE.get_or_init(|| {
        Regex::new(r"(?i)[A-Z0-9_]{3,16}").expect("username token regex should compile")
    })
}

fn is_name_segment_separator(ch: char) -> bool {
    matches!(
        ch,
        '|' | '/' | '\\' | ':' | ';' | '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>' | '-'
    )
}

fn ignored_discord_name_label(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return true;
    }

    if trimmed.len() <= 4
        && trimmed
            .chars()
            .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit())
    {
        return true;
    }

    matches!(
        trimmed.to_ascii_lowercase().as_str(),
        "owner"
            | "chief"
            | "strategist"
            | "captain"
            | "recruiter"
            | "recruit"
            | "trial"
            | "officer"
            | "member"
            | "guild"
            | "community"
            | "branch"
            | "root"
            | "guest"
            | "sequoia"
    )
}

fn structural_name_segments(value: &str) -> Vec<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut current = String::new();

    for ch in trimmed.chars() {
        if is_name_segment_separator(ch) {
            let segment = current.trim();
            if !segment.is_empty() && seen.insert(segment.to_ascii_lowercase()) {
                out.push(segment.to_string());
            }
            current.clear();
        } else {
            current.push(ch);
        }
    }

    let segment = current.trim();
    if !segment.is_empty() && seen.insert(segment.to_ascii_lowercase()) {
        out.push(segment.to_string());
    }

    if seen.insert(trimmed.to_ascii_lowercase()) {
        out.push(trimmed.to_string());
    }

    out
}

fn exact_name_candidates(value: &str) -> Vec<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    let mut seen = HashSet::new();

    if is_minecraft_username_candidate(trimmed)
        && !ignored_discord_name_label(trimmed)
        && seen.insert(trimmed.to_ascii_lowercase())
    {
        out.push(trimmed.to_string());
    }

    let mut regex_hits = username_token_regex()
        .find_iter(trimmed)
        .map(|capture| capture.as_str().to_string())
        .filter(|token| {
            is_minecraft_username_candidate(token)
                && !ignored_discord_name_label(token)
                && seen.insert(token.to_ascii_lowercase())
        })
        .collect::<Vec<_>>();
    regex_hits.sort_by_key(|candidate| Reverse(candidate.len()));
    out.extend(regex_hits);

    out
}

fn normalized_name_candidates(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for segment in structural_name_segments(value) {
        if ignored_discord_name_label(&segment) {
            continue;
        }

        let normalized = normalize_name(&segment);
        if (MIN_MINECRAFT_USERNAME_LEN..=MAX_MINECRAFT_USERNAME_LEN).contains(&normalized.len())
            && seen.insert(normalized.clone())
        {
            out.push(normalized);
        }
    }

    out
}

fn member_name_values(member: &Member) -> Vec<String> {
    let mut values: Vec<&str> = Vec::new();
    if let Some(nick) = member.nick.as_deref() {
        values.push(nick);
    }
    if let Some(global_name) = member.user.global_name.as_deref() {
        values.push(global_name);
    }
    values.push(member.user.name.as_str());

    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for value in values {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            continue;
        }
        if seen.insert(trimmed.to_ascii_lowercase()) {
            out.push(trimmed.to_string());
        }
    }
    out
}

fn preferred_display_name(member: &Member) -> String {
    member
        .nick
        .as_deref()
        .or(member.user.global_name.as_deref())
        .unwrap_or(member.user.name.as_str())
        .trim()
        .to_string()
}

fn preferred_display_name_from_update(event: &GuildMemberUpdateEvent) -> String {
    event
        .nick
        .as_deref()
        .or(event.user.global_name.as_deref())
        .unwrap_or(event.user.name.as_str())
        .trim()
        .to_string()
}

fn build_normalized_join_index(
    exact: &HashMap<String, WynnMemberJoin>,
) -> HashMap<String, WynnMemberJoin> {
    let mut normalized: HashMap<String, WynnMemberJoin> = HashMap::new();
    let mut ambiguous: HashSet<String> = HashSet::new();

    for entry in exact.values() {
        let key = normalize_name(&entry.username);
        if key.is_empty() || ambiguous.contains(&key) {
            continue;
        }

        if let Some(existing) = normalized.get(&key) {
            if !existing.username.eq_ignore_ascii_case(&entry.username) {
                normalized.remove(&key);
                ambiguous.insert(key);
            }
            continue;
        }

        normalized.insert(key, entry.clone());
    }

    normalized
}

fn match_wynn_member(
    member: &Member,
    exact: &HashMap<String, WynnMemberJoin>,
    normalized: &HashMap<String, WynnMemberJoin>,
) -> Option<WynnMemberJoin> {
    let values = member_name_values(member);

    for value in &values {
        for candidate in exact_name_candidates(value) {
            if let Some(found) = exact.get(&candidate.to_ascii_lowercase()) {
                return Some(found.clone());
            }
        }
    }

    for value in &values {
        for candidate in normalized_name_candidates(value) {
            if let Some(found) = normalized.get(&candidate) {
                return Some(found.clone());
            }
        }
    }

    None
}

fn resolve_recruit_since(
    existing_recruit_since: Option<chrono::DateTime<chrono::Utc>>,
    recruit_since_hint: Option<chrono::DateTime<chrono::Utc>>,
) -> (Option<chrono::DateTime<chrono::Utc>>, bool) {
    match (existing_recruit_since, recruit_since_hint) {
        (Some(existing), Some(hint)) if hint > existing => (Some(hint), true),
        (Some(existing), _) => (Some(existing), false),
        (None, Some(hint)) => (Some(hint), false),
        (None, None) => (None, false),
    }
}

fn member_has_tracking_role(member: &Member, cfg: &MonitorConfig) -> bool {
    member
        .roles
        .iter()
        .any(|role_id| *role_id == cfg.recruit_role_id || cfg.promoted_role_ids.contains(role_id))
}

async fn table_exists(db: &PgPool, table_name: &str) -> bool {
    sqlx::query_scalar("SELECT COALESCE(to_regclass($1) IS NOT NULL, false)")
        .bind(table_name)
        .fetch_one(db)
        .await
        .unwrap_or(false)
}

async fn backend_activity_schema_available(db: &PgPool) -> bool {
    table_exists(db, "public.players").await
        && table_exists(db, "public.player_snapshots").await
        && table_exists(db, "public.global_data").await
}

async fn backend_graid_breakdown_available(db: &PgPool) -> bool {
    table_exists(db, "public.player_snapshot_guild_raids").await
}

async fn fetch_backend_raid_baseline(
    activity_db: &PgPool,
    username: &str,
    recruit_since: chrono::DateTime<chrono::Utc>,
) -> Result<Option<BackendRaidBaselineRow>> {
    let use_breakdown = backend_graid_breakdown_available(activity_db).await;
    let query = if use_breakdown {
        r#"
        SELECT COALESCE(SUM(psgr.total_count)::bigint, gd.guild_raids::bigint) AS baseline_total,
               ps.created_at AS baseline_scraped_at
        FROM players p
        JOIN player_snapshots ps
          ON ps.player_uuid = p.uuid
        LEFT JOIN global_data gd
          ON gd.player_snapshot_id = ps.id
        LEFT JOIN player_snapshot_guild_raids psgr
          ON psgr.player_snapshot_id = ps.id
        WHERE lower(p.username) = lower($1)
        GROUP BY ps.id, ps.created_at, gd.guild_raids
        HAVING COALESCE(SUM(psgr.total_count)::bigint, gd.guild_raids::bigint) IS NOT NULL
        ORDER BY
            CASE WHEN ps.created_at >= $2 THEN 0 ELSE 1 END,
            CASE WHEN ps.created_at >= $2 THEN ps.created_at END ASC,
            CASE WHEN ps.created_at < $2 THEN ps.created_at END DESC,
            ps.id DESC
        LIMIT 1
        "#
    } else {
        r#"
        SELECT gd.guild_raids::bigint AS baseline_total,
               ps.created_at AS baseline_scraped_at
        FROM players p
        JOIN player_snapshots ps
          ON ps.player_uuid = p.uuid
        LEFT JOIN global_data gd
          ON gd.player_snapshot_id = ps.id
        WHERE lower(p.username) = lower($1)
          AND gd.guild_raids IS NOT NULL
        ORDER BY
            CASE WHEN ps.created_at >= $2 THEN 0 ELSE 1 END,
            CASE WHEN ps.created_at >= $2 THEN ps.created_at END ASC,
            CASE WHEN ps.created_at < $2 THEN ps.created_at END DESC,
            ps.id DESC
        LIMIT 1
        "#
    };

    sqlx::query_as(query)
        .bind(username)
        .bind(recruit_since)
        .fetch_optional(activity_db)
        .await
        .with_context(|| format!("failed to fetch backend graid baseline for {username}"))
}

#[derive(sqlx::FromRow)]
struct TrackingRow {
    recruit_since: Option<chrono::DateTime<chrono::Utc>>,
    wynn_username: Option<String>,
    wynn_rank: Option<String>,
    discord_display_name: Option<String>,
    raid_baseline_total: Option<i64>,
    raid_baseline_scraped_at: Option<chrono::DateTime<chrono::Utc>>,
}

async fn upsert_member_state(
    db: &PgPool,
    cfg: &MonitorConfig,
    user_id: UserId,
    roles: &[RoleId],
    recruit_since_hint: Option<chrono::DateTime<chrono::Utc>>,
    wynn_username_hint: Option<&str>,
    wynn_rank_hint: Option<&str>,
    discord_display_name_hint: Option<&str>,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<()> {
    let source_guild_id = cfg.source_guild_id.get() as i64;
    let discord_user_id = user_id.get() as i64;

    let existing: Option<TrackingRow> = sqlx::query_as(
        "SELECT recruit_since, wynn_username, wynn_rank, discord_display_name, raid_baseline_total, raid_baseline_scraped_at FROM recruit_tracking_state WHERE source_guild_id = $1 AND discord_user_id = $2",
    )
    .bind(source_guild_id)
    .bind(discord_user_id)
    .fetch_optional(db)
    .await?;

    let has_recruit = roles.iter().any(|role_id| *role_id == cfg.recruit_role_id);
    let promoted_role = roles
        .iter()
        .copied()
        .find(|role_id| cfg.promoted_role_ids.contains(role_id));

    let wynn_rank = wynn_rank_hint
        .map(ToOwned::to_owned)
        .or(existing.as_ref().and_then(|r| r.wynn_rank.clone()));
    let ingame_promoted = wynn_rank
        .as_deref()
        .map(|rank| !rank.eq_ignore_ascii_case("recruit"))
        .unwrap_or(false);

    let display_name = discord_display_name_hint.map(ToOwned::to_owned).or(existing
        .as_ref()
        .and_then(|r| r.discord_display_name.clone()));

    let existing_recruit_since = existing.as_ref().and_then(|r| r.recruit_since);
    let (resolved_recruit_since, is_new_guild_join_cycle) =
        resolve_recruit_since(existing_recruit_since, recruit_since_hint);
    if is_new_guild_join_cycle {
        if let (Some(previous_join), Some(next_join)) = (existing_recruit_since, recruit_since_hint)
        {
            tracing::info!(
                "Detected newer Wynncraft guild join; resetting raid baseline (guild={}, user={}, old_join={}, new_join={})",
                source_guild_id,
                discord_user_id,
                previous_join,
                next_join
            );
        }
    }
    let (raid_baseline_total, raid_baseline_scraped_at) = if is_new_guild_join_cycle {
        (None, None)
    } else {
        (
            existing.as_ref().and_then(|r| r.raid_baseline_total),
            existing.as_ref().and_then(|r| r.raid_baseline_scraped_at),
        )
    };

    let (
        new_state,
        recruit_since,
        wynn_username,
        discord_display_name,
        promoted_at,
        promoted_role_id,
    ) = if let Some(role_id) = promoted_role {
        (
            "promoted".to_string(),
            resolved_recruit_since,
            existing.as_ref().and_then(|r| r.wynn_username.clone()),
            display_name,
            Some(now),
            Some(role_id.get() as i64),
        )
    } else if ingame_promoted {
        (
            "promoted".to_string(),
            resolved_recruit_since,
            wynn_username_hint
                .map(ToOwned::to_owned)
                .or(existing.as_ref().and_then(|r| r.wynn_username.clone())),
            display_name,
            Some(now),
            None::<i64>,
        )
    } else if has_recruit {
        let recruit_since = resolved_recruit_since;
        let wynn_username = wynn_username_hint
            .map(ToOwned::to_owned)
            .or(existing.as_ref().and_then(|r| r.wynn_username.clone()));
        (
            "recruit".to_string(),
            recruit_since,
            wynn_username,
            display_name,
            None,
            None::<i64>,
        )
    } else {
        (
            "other".to_string(),
            existing.as_ref().and_then(|r| r.recruit_since),
            existing.as_ref().and_then(|r| r.wynn_username.clone()),
            display_name,
            None,
            None::<i64>,
        )
    };

    sqlx::query(
        r#"
        INSERT INTO recruit_tracking_state (
            source_guild_id,
            discord_user_id,
            state,
            recruit_since,
            wynn_username,
            wynn_rank,
            discord_display_name,
            raid_baseline_total,
            raid_baseline_scraped_at,
            promoted_at,
            promoted_role_id,
            last_synced_at,
            updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $12)
        ON CONFLICT (source_guild_id, discord_user_id) DO UPDATE SET
            state = EXCLUDED.state,
            recruit_since = EXCLUDED.recruit_since,
            wynn_username = EXCLUDED.wynn_username,
            wynn_rank = EXCLUDED.wynn_rank,
            discord_display_name = EXCLUDED.discord_display_name,
            raid_baseline_total = EXCLUDED.raid_baseline_total,
            raid_baseline_scraped_at = EXCLUDED.raid_baseline_scraped_at,
            promoted_at = EXCLUDED.promoted_at,
            promoted_role_id = EXCLUDED.promoted_role_id,
            last_synced_at = EXCLUDED.last_synced_at,
            updated_at = EXCLUDED.updated_at
        "#,
    )
    .bind(source_guild_id)
    .bind(discord_user_id)
    .bind(new_state)
    .bind(recruit_since)
    .bind(wynn_username)
    .bind(wynn_rank)
    .bind(discord_display_name)
    .bind(raid_baseline_total)
    .bind(raid_baseline_scraped_at)
    .bind(promoted_at)
    .bind(promoted_role_id)
    .bind(now)
    .execute(db)
    .await?;

    Ok(())
}

async fn mark_member_left(
    db: &PgPool,
    guild_id: GuildId,
    user_id: UserId,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<()> {
    sqlx::query(
        r#"
        INSERT INTO recruit_tracking_state (
            source_guild_id,
            discord_user_id,
            state,
            wynn_username,
            wynn_rank,
            last_synced_at,
            updated_at
        )
        VALUES ($1, $2, 'left', NULL, NULL, $3, $3)
        ON CONFLICT (source_guild_id, discord_user_id) DO UPDATE SET
            state = 'left',
            wynn_username = NULL,
            wynn_rank = NULL,
            promoted_at = NULL,
            promoted_role_id = NULL,
            last_synced_at = EXCLUDED.last_synced_at,
            updated_at = EXCLUDED.updated_at
        "#,
    )
    .bind(guild_id.get() as i64)
    .bind(user_id.get() as i64)
    .bind(now)
    .execute(db)
    .await?;

    Ok(())
}

async fn full_sync_members(http: &serenity::http::Http, state: &MonitorState) -> Result<()> {
    let guild_id = state.cfg.source_guild_id;
    let mut after: Option<UserId> = None;
    let mut seen_user_ids: Vec<i64> = Vec::new();
    let now = chrono::Utc::now();
    let wynn_exact = match fetch_wynn_member_joins(&state.cfg, &state.http).await {
        Ok(joins) => joins,
        Err(e) => {
            tracing::warn!(
                "Failed to fetch Wynncraft guild data; using previous recruit_since values: {e}"
            );
            HashMap::new()
        }
    };
    let wynn_normalized = build_normalized_join_index(&wynn_exact);
    let mut matched_recruits = 0usize;
    let mut unmatched_recruits = 0usize;

    loop {
        let members = guild_id
            .members(http, Some(1000), after)
            .await
            .context("failed to fetch guild members for full sync")?;

        if members.is_empty() {
            break;
        }

        for member in &members {
            let has_recruit_role = member
                .roles
                .iter()
                .any(|role_id| *role_id == state.cfg.recruit_role_id);
            let has_promoted_role = member
                .roles
                .iter()
                .any(|role_id| state.cfg.promoted_role_ids.contains(role_id));
            let has_tracking_role = member_has_tracking_role(member, &state.cfg);
            let matched_wynn_member = if has_tracking_role && !wynn_exact.is_empty() {
                match_wynn_member(member, &wynn_exact, &wynn_normalized)
            } else {
                None
            };
            let ingame_promoted = matched_wynn_member
                .as_ref()
                .map(|m| !m.rank.is_recruit())
                .unwrap_or(false);
            let needs_recruit_tracking = has_recruit_role && !has_promoted_role && !ingame_promoted;

            if needs_recruit_tracking {
                if matched_wynn_member.is_some() {
                    matched_recruits += 1;
                } else {
                    unmatched_recruits += 1;
                }
            }
            let display_name = preferred_display_name(member);

            upsert_member_state(
                &state.db,
                &state.cfg,
                member.user.id,
                &member.roles,
                matched_wynn_member.as_ref().map(|m| m.joined_at),
                matched_wynn_member.as_ref().map(|m| m.username.as_str()),
                matched_wynn_member.as_ref().map(|m| m.rank.as_str()),
                Some(display_name.as_str()),
                now,
            )
            .await?;
            seen_user_ids.push(member.user.id.get() as i64);
        }

        after = members.last().map(|member| member.user.id);
        if members.len() < 1000 {
            break;
        }
    }

    if seen_user_ids.is_empty() {
        sqlx::query(
            r#"
            UPDATE recruit_tracking_state
            SET state = 'left',
                last_synced_at = $2,
                updated_at = $2
            WHERE source_guild_id = $1
            "#,
        )
        .bind(guild_id.get() as i64)
        .bind(now)
        .execute(&state.db)
        .await?;
    } else {
        sqlx::query(
            r#"
            UPDATE recruit_tracking_state
            SET state = 'left',
                last_synced_at = $3,
                updated_at = $3
            WHERE source_guild_id = $1
              AND NOT (discord_user_id = ANY($2::bigint[]))
            "#,
        )
        .bind(guild_id.get() as i64)
        .bind(&seen_user_ids)
        .bind(now)
        .execute(&state.db)
        .await?;
    }

    tracing::info!(
        "Recruit full sync complete: synced_members={} matched_recruits={} unmatched_recruits={} wynn_roster_size={}",
        seen_user_ids.len(),
        matched_recruits,
        unmatched_recruits,
        wynn_exact.len()
    );
    Ok(())
}

async fn hydrate_missing_raid_baselines(
    db: &PgPool,
    activity_db: &PgPool,
    source_guild_id: i64,
) -> Result<()> {
    if backend_activity_schema_available(activity_db).await {
        let recruit_rows: Vec<RecruitBaselineRow> = sqlx::query_as(
            r#"
            SELECT discord_user_id,
                   recruit_since,
                   wynn_username,
                   raid_baseline_total,
                   raid_baseline_scraped_at
            FROM recruit_tracking_state
            WHERE source_guild_id = $1
              AND state = 'recruit'
              AND recruit_since IS NOT NULL
              AND wynn_username IS NOT NULL
            "#,
        )
        .bind(source_guild_id)
        .fetch_all(db)
        .await?;

        let checked_rows = recruit_rows.len() as i64;
        if checked_rows == 0 {
            tracing::info!(
                "Guild raid baseline refresh: guild={} checked=0 refreshed=0 missing=0",
                source_guild_id
            );
            return Ok(());
        }

        let mut refreshed_rows = 0i64;
        let mut missing_rows = 0i64;

        for row in recruit_rows {
            let Some(username) = row.wynn_username.as_deref() else {
                missing_rows += 1;
                continue;
            };

            let Some(baseline) =
                fetch_backend_raid_baseline(activity_db, username, row.recruit_since).await?
            else {
                missing_rows += 1;
                continue;
            };

            let Some(total) = baseline.baseline_total else {
                missing_rows += 1;
                continue;
            };

            if row.raid_baseline_total == Some(total)
                && row.raid_baseline_scraped_at == Some(baseline.baseline_scraped_at)
            {
                continue;
            }

            let result = sqlx::query(
                r#"
                UPDATE recruit_tracking_state
                SET raid_baseline_total = $4,
                    raid_baseline_scraped_at = $5,
                    updated_at = now()
                WHERE source_guild_id = $1
                  AND discord_user_id = $2
                  AND recruit_since = $3
                "#,
            )
            .bind(source_guild_id)
            .bind(row.discord_user_id)
            .bind(row.recruit_since)
            .bind(total)
            .bind(baseline.baseline_scraped_at)
            .execute(db)
            .await?;

            refreshed_rows += result.rows_affected() as i64;
        }

        tracing::info!(
            "Guild raid baseline refresh: guild={} checked={} refreshed={} missing={}",
            source_guild_id,
            checked_rows,
            refreshed_rows,
            missing_rows
        );
        return Ok(());
    }

    let checked_rows: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)::bigint
        FROM recruit_tracking_state
        WHERE source_guild_id = $1
          AND recruit_since IS NOT NULL
          AND wynn_username IS NOT NULL
          AND raid_baseline_total IS NULL
        "#,
    )
    .bind(source_guild_id)
    .fetch_one(db)
    .await?;

    if checked_rows == 0 {
        tracing::info!(
            "Guild raid baseline hydration: guild={} checked=0 backfilled=0 unresolved=0",
            source_guild_id
        );
        return Ok(());
    }

    let guild_snapshot_available = table_exists(db, "public.guild_snapshot").await;
    let player_history_available = table_exists(db, "public.player_data_history").await;

    if !guild_snapshot_available && !player_history_available {
        tracing::warn!(
            "No backend or local activity history tables are available; guild raid baseline hydration skipped for guild={}",
            source_guild_id
        );
        return Ok(());
    }

    let backfilled_rows = if guild_snapshot_available && player_history_available {
        sqlx::query(
            r#"
                WITH candidates AS (
                    SELECT t.source_guild_id
                         , t.discord_user_id
                         , COALESCE(gs.baseline_total, ph.baseline_total) AS baseline_total
                         , COALESCE(gs.baseline_scraped_at, ph.baseline_scraped_at) AS baseline_scraped_at
                    FROM recruit_tracking_state t
                    LEFT JOIN LATERAL (
                        SELECT COALESCE(
                                   NULLIF(gs.guild_data #>> ARRAY['members', 'owner', t.wynn_username, 'guildRaids', 'total'], '')::bigint,
                                   NULLIF(gs.guild_data #>> ARRAY['members', 'chief', t.wynn_username, 'guildRaids', 'total'], '')::bigint,
                                   NULLIF(gs.guild_data #>> ARRAY['members', 'strategist', t.wynn_username, 'guildRaids', 'total'], '')::bigint,
                                   NULLIF(gs.guild_data #>> ARRAY['members', 'captain', t.wynn_username, 'guildRaids', 'total'], '')::bigint,
                                   NULLIF(gs.guild_data #>> ARRAY['members', 'recruiter', t.wynn_username, 'guildRaids', 'total'], '')::bigint,
                                   NULLIF(gs.guild_data #>> ARRAY['members', 'recruit', t.wynn_username, 'guildRaids', 'total'], '')::bigint
                               ) AS baseline_total,
                               gs.updated_at AS baseline_scraped_at
                        FROM guild_snapshot gs
                        WHERE gs.guild_data #> ARRAY['members', 'owner', t.wynn_username] IS NOT NULL
                           OR gs.guild_data #> ARRAY['members', 'chief', t.wynn_username] IS NOT NULL
                           OR gs.guild_data #> ARRAY['members', 'strategist', t.wynn_username] IS NOT NULL
                           OR gs.guild_data #> ARRAY['members', 'captain', t.wynn_username] IS NOT NULL
                           OR gs.guild_data #> ARRAY['members', 'recruiter', t.wynn_username] IS NOT NULL
                           OR gs.guild_data #> ARRAY['members', 'recruit', t.wynn_username] IS NOT NULL
                        ORDER BY
                            CASE WHEN gs.updated_at >= t.recruit_since THEN 0 ELSE 1 END,
                            CASE WHEN gs.updated_at >= t.recruit_since THEN gs.updated_at END ASC,
                            CASE WHEN gs.updated_at < t.recruit_since THEN gs.updated_at END DESC
                        LIMIT 1
                    ) gs ON TRUE
                    LEFT JOIN LATERAL (
                        SELECT CASE
                                   WHEN jsonb_typeof(ph.global_data->'guildRaids'->'total') = 'number'
                                       THEN (ph.global_data->'guildRaids'->>'total')::bigint
                                   ELSE NULL
                               END AS baseline_total,
                               ph.scraped_at AS baseline_scraped_at
                        FROM player_data_history ph
                        WHERE lower(ph.username) = lower(t.wynn_username)
                          AND jsonb_typeof(ph.global_data->'guildRaids'->'total') = 'number'
                        ORDER BY
                            CASE WHEN ph.scraped_at >= t.recruit_since THEN 0 ELSE 1 END,
                            CASE WHEN ph.scraped_at >= t.recruit_since THEN ph.scraped_at END ASC,
                            CASE WHEN ph.scraped_at < t.recruit_since THEN ph.scraped_at END DESC
                        LIMIT 1
                    ) ph ON TRUE
                    WHERE t.source_guild_id = $1
                      AND t.recruit_since IS NOT NULL
                      AND t.wynn_username IS NOT NULL
                      AND t.raid_baseline_total IS NULL
                      AND COALESCE(gs.baseline_total, ph.baseline_total) IS NOT NULL
                )
                UPDATE recruit_tracking_state t
                SET raid_baseline_total = c.baseline_total,
                    raid_baseline_scraped_at = c.baseline_scraped_at,
                    updated_at = now()
                FROM candidates c
                WHERE t.source_guild_id = c.source_guild_id
                  AND t.discord_user_id = c.discord_user_id
                  AND t.raid_baseline_total IS NULL
            "#,
        )
        .bind(source_guild_id)
        .execute(db)
        .await?
        .rows_affected() as i64
    } else if guild_snapshot_available {
        sqlx::query(
            r#"
                WITH candidates AS (
                    SELECT t.source_guild_id
                         , t.discord_user_id
                         , gs.baseline_total
                         , gs.baseline_scraped_at
                    FROM recruit_tracking_state t
                    JOIN LATERAL (
                        SELECT COALESCE(
                                   NULLIF(gs.guild_data #>> ARRAY['members', 'owner', t.wynn_username, 'guildRaids', 'total'], '')::bigint,
                                   NULLIF(gs.guild_data #>> ARRAY['members', 'chief', t.wynn_username, 'guildRaids', 'total'], '')::bigint,
                                   NULLIF(gs.guild_data #>> ARRAY['members', 'strategist', t.wynn_username, 'guildRaids', 'total'], '')::bigint,
                                   NULLIF(gs.guild_data #>> ARRAY['members', 'captain', t.wynn_username, 'guildRaids', 'total'], '')::bigint,
                                   NULLIF(gs.guild_data #>> ARRAY['members', 'recruiter', t.wynn_username, 'guildRaids', 'total'], '')::bigint,
                                   NULLIF(gs.guild_data #>> ARRAY['members', 'recruit', t.wynn_username, 'guildRaids', 'total'], '')::bigint
                               ) AS baseline_total,
                               gs.updated_at AS baseline_scraped_at
                        FROM guild_snapshot gs
                        WHERE gs.guild_data #> ARRAY['members', 'owner', t.wynn_username] IS NOT NULL
                           OR gs.guild_data #> ARRAY['members', 'chief', t.wynn_username] IS NOT NULL
                           OR gs.guild_data #> ARRAY['members', 'strategist', t.wynn_username] IS NOT NULL
                           OR gs.guild_data #> ARRAY['members', 'captain', t.wynn_username] IS NOT NULL
                           OR gs.guild_data #> ARRAY['members', 'recruiter', t.wynn_username] IS NOT NULL
                           OR gs.guild_data #> ARRAY['members', 'recruit', t.wynn_username] IS NOT NULL
                        ORDER BY
                            CASE WHEN gs.updated_at >= t.recruit_since THEN 0 ELSE 1 END,
                            CASE WHEN gs.updated_at >= t.recruit_since THEN gs.updated_at END ASC,
                            CASE WHEN gs.updated_at < t.recruit_since THEN gs.updated_at END DESC
                        LIMIT 1
                    ) gs ON TRUE
                    WHERE t.source_guild_id = $1
                      AND t.recruit_since IS NOT NULL
                      AND t.wynn_username IS NOT NULL
                      AND t.raid_baseline_total IS NULL
                      AND gs.baseline_total IS NOT NULL
                )
                UPDATE recruit_tracking_state t
                SET raid_baseline_total = c.baseline_total,
                    raid_baseline_scraped_at = c.baseline_scraped_at,
                    updated_at = now()
                FROM candidates c
                WHERE t.source_guild_id = c.source_guild_id
                  AND t.discord_user_id = c.discord_user_id
                  AND t.raid_baseline_total IS NULL
            "#,
        )
        .bind(source_guild_id)
        .execute(db)
        .await?
        .rows_affected() as i64
    } else {
        sqlx::query(
            r#"
                WITH candidates AS (
                    SELECT t.source_guild_id
                         , t.discord_user_id
                         , ph.baseline_total
                         , ph.baseline_scraped_at
                    FROM recruit_tracking_state t
                    JOIN LATERAL (
                        SELECT CASE
                                   WHEN jsonb_typeof(ph.global_data->'guildRaids'->'total') = 'number'
                                       THEN (ph.global_data->'guildRaids'->>'total')::bigint
                                   ELSE NULL
                               END AS baseline_total,
                               ph.scraped_at AS baseline_scraped_at
                        FROM player_data_history ph
                        WHERE lower(ph.username) = lower(t.wynn_username)
                          AND jsonb_typeof(ph.global_data->'guildRaids'->'total') = 'number'
                        ORDER BY
                            CASE WHEN ph.scraped_at >= t.recruit_since THEN 0 ELSE 1 END,
                            CASE WHEN ph.scraped_at >= t.recruit_since THEN ph.scraped_at END ASC,
                            CASE WHEN ph.scraped_at < t.recruit_since THEN ph.scraped_at END DESC
                        LIMIT 1
                    ) ph ON TRUE
                    WHERE t.source_guild_id = $1
                      AND t.recruit_since IS NOT NULL
                      AND t.wynn_username IS NOT NULL
                      AND t.raid_baseline_total IS NULL
                      AND ph.baseline_total IS NOT NULL
                )
                UPDATE recruit_tracking_state t
                SET raid_baseline_total = c.baseline_total,
                    raid_baseline_scraped_at = c.baseline_scraped_at,
                    updated_at = now()
                FROM candidates c
                WHERE t.source_guild_id = c.source_guild_id
                  AND t.discord_user_id = c.discord_user_id
                  AND t.raid_baseline_total IS NULL
            "#,
        )
        .bind(source_guild_id)
        .execute(db)
        .await?
        .rows_affected() as i64
    };

    let unresolved_rows = (checked_rows - backfilled_rows).max(0);
    tracing::info!(
        "Guild raid baseline hydration: guild={} checked={} backfilled={} unresolved={}",
        source_guild_id,
        checked_rows,
        backfilled_rows,
        unresolved_rows
    );
    Ok(())
}

#[derive(Clone, sqlx::FromRow)]
struct RecruitAlertCandidate {
    discord_user_id: i64,
    recruit_since: chrono::DateTime<chrono::Utc>,
    wynn_username: Option<String>,
    discord_display_name: Option<String>,
    raid_completions: Option<i64>,
    raid_since_join: Option<i64>,
    war_completions: Option<i64>,
    war_since_join: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct RecruitAlertCandidateRow {
    discord_user_id: i64,
    recruit_since: chrono::DateTime<chrono::Utc>,
    wynn_username: Option<String>,
    discord_display_name: Option<String>,
}

#[derive(sqlx::FromRow)]
struct RecruitBaselineRow {
    discord_user_id: i64,
    recruit_since: chrono::DateTime<chrono::Utc>,
    wynn_username: Option<String>,
    raid_baseline_total: Option<i64>,
    raid_baseline_scraped_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(sqlx::FromRow)]
struct Day4ReviewLinkRow {
    channel_id: i64,
    message_id: i64,
    thread_id: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct BackendRaidBaselineRow {
    baseline_total: Option<i64>,
    baseline_scraped_at: chrono::DateTime<chrono::Utc>,
}

#[derive(sqlx::FromRow)]
struct UnhandledRecruitRow {
    discord_user_id: i64,
    recruit_since: chrono::DateTime<chrono::Utc>,
    wynn_username: Option<String>,
    discord_display_name: Option<String>,
}

#[derive(Clone, Copy, Debug)]
enum NotificationRoleCommandAction {
    Toggle,
    Subscribe,
    Unsubscribe,
    Status,
}

#[derive(Clone, Copy, Debug)]
enum PreviewAlertKind {
    WarningDay4,
    EscalationDay7,
}

impl PreviewAlertKind {
    fn elapsed_days(self) -> i64 {
        match self {
            Self::WarningDay4 => 4,
            Self::EscalationDay7 => 7,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ReviewThreadTestTarget {
    DiscordUserId(i64),
    WynnUsername(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PlayerStatsCommandRequest {
    username: String,
    page: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PlayerStatsComponentRequest {
    username: String,
    page: usize,
}

struct PlayerStatsMessagePayload {
    content: String,
    filename: String,
    png: Vec<u8>,
    components: Vec<CreateActionRow>,
}

impl PlayerStatsMessagePayload {
    fn into_edit_message(self) -> EditMessage {
        EditMessage::new()
            .content(self.content)
            .new_attachment(CreateAttachment::bytes(self.png, self.filename))
            .components(self.components)
            .allowed_mentions(
                CreateAllowedMentions::new()
                    .all_users(false)
                    .all_roles(false)
                    .everyone(false)
                    .replied_user(false),
            )
    }

    fn into_interaction_message(self) -> CreateInteractionResponseMessage {
        CreateInteractionResponseMessage::new()
            .content(self.content)
            .add_file(CreateAttachment::bytes(self.png, self.filename))
            .components(self.components)
            .allowed_mentions(
                CreateAllowedMentions::new()
                    .all_users(false)
                    .all_roles(false)
                    .everyone(false)
                    .replied_user(false),
            )
    }

    fn into_edit_interaction_response(self) -> EditInteractionResponse {
        EditInteractionResponse::new()
            .content(self.content)
            .new_attachment(CreateAttachment::bytes(self.png, self.filename))
            .components(self.components)
            .allowed_mentions(
                CreateAllowedMentions::new()
                    .all_users(false)
                    .all_roles(false)
                    .everyone(false)
                    .replied_user(false),
            )
    }
}

fn parse_discord_user_id_like(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    let candidate = trimmed
        .strip_prefix("<@")
        .and_then(|value| value.strip_suffix('>'))
        .map(|value| value.strip_prefix('!').unwrap_or(value))
        .unwrap_or(trimmed);

    if candidate.is_empty() || !candidate.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }

    candidate.parse::<i64>().ok()
}

fn parse_review_thread_test_target(raw: &str) -> ReviewThreadTestTarget {
    match parse_discord_user_id_like(raw) {
        Some(discord_user_id) => ReviewThreadTestTarget::DiscordUserId(discord_user_id),
        None => ReviewThreadTestTarget::WynnUsername(raw.trim().to_string()),
    }
}

fn parse_notification_role_command(input: &str) -> Option<Result<NotificationRoleCommandAction>> {
    let mut parts = input.split_whitespace();
    let command = parts.next()?.to_ascii_lowercase();
    if command != NOTIFY_ROLE_COMMAND_PRIMARY && command != NOTIFY_ROLE_COMMAND_ALIAS {
        return None;
    }

    let action = match parts.next().map(|s| s.to_ascii_lowercase()) {
        None => NotificationRoleCommandAction::Toggle,
        Some(value) if value == "toggle" => NotificationRoleCommandAction::Toggle,
        Some(value) if value == "on" || value == "subscribe" || value == "enable" => {
            NotificationRoleCommandAction::Subscribe
        }
        Some(value) if value == "off" || value == "unsubscribe" || value == "disable" => {
            NotificationRoleCommandAction::Unsubscribe
        }
        Some(value) if value == "status" => NotificationRoleCommandAction::Status,
        _ => {
            return Some(Err(anyhow::anyhow!(
                "Usage: `{NOTIFY_ROLE_COMMAND_PRIMARY} [on|off|toggle|status]`"
            )));
        }
    };

    if parts.next().is_some() {
        return Some(Err(anyhow::anyhow!(
            "Usage: `{NOTIFY_ROLE_COMMAND_PRIMARY} [on|off|toggle|status]`"
        )));
    }

    Some(Ok(action))
}

fn parse_preview_command(input: &str) -> Option<Result<PreviewAlertKind>> {
    let mut parts = input.split_whitespace();
    let command = parts.next()?.to_ascii_lowercase();
    if command != PREVIEW_COMMAND_PRIMARY && command != PREVIEW_COMMAND_ALIAS {
        return None;
    }

    let kind = match parts.next().map(|s| s.to_ascii_lowercase()) {
        None => PreviewAlertKind::WarningDay4,
        Some(value) if value == "4" || value == "day4" || value == "warning" => {
            PreviewAlertKind::WarningDay4
        }
        Some(value) if value == "7" || value == "day7" || value == "escalation" => {
            PreviewAlertKind::EscalationDay7
        }
        _ => {
            return Some(Err(anyhow::anyhow!(
                "Usage: `{PREVIEW_COMMAND_PRIMARY} [4|7|warning|escalation]`"
            )));
        }
    };

    if parts.next().is_some() {
        return Some(Err(anyhow::anyhow!(
            "Usage: `{PREVIEW_COMMAND_PRIMARY} [4|7|warning|escalation]`"
        )));
    }

    Some(Ok(kind))
}

fn parse_unhandled_command(input: &str) -> Option<Result<i32>> {
    let mut parts = input.split_whitespace();
    let command = parts.next()?.to_ascii_lowercase();
    if command != UNHANDLED_COMMAND_PRIMARY && command != UNHANDLED_COMMAND_ALIAS {
        return None;
    }

    let threshold = match parts.next() {
        None => 4,
        Some(raw) => match raw.to_ascii_lowercase().as_str() {
            "day4" | "warning" => 4,
            "day7" | "escalation" => 7,
            other => match other.parse::<i32>() {
                Ok(value) if (MIN_UNHANDLED_DAY..=MAX_UNHANDLED_DAY).contains(&value) => value,
                _ => {
                    return Some(Err(anyhow::anyhow!(
                        "Usage: `{UNHANDLED_COMMAND_PRIMARY} [day]` where day is {}-{} (aliases: warning=4, escalation=7)",
                        MIN_UNHANDLED_DAY,
                        MAX_UNHANDLED_DAY
                    )));
                }
            },
        },
    };

    if parts.next().is_some() {
        return Some(Err(anyhow::anyhow!(
            "Usage: `{UNHANDLED_COMMAND_PRIMARY} [day]` where day is {}-{}",
            MIN_UNHANDLED_DAY,
            MAX_UNHANDLED_DAY
        )));
    }

    Some(Ok(threshold))
}

fn parse_run_check_command(input: &str) -> Option<Result<()>> {
    let mut parts = input.split_whitespace();
    let command = parts.next()?.to_ascii_lowercase();
    if command != RUN_CHECK_COMMAND_PRIMARY && command != RUN_CHECK_COMMAND_ALIAS {
        return None;
    }

    if parts.next().is_some() {
        return Some(Err(anyhow::anyhow!("Usage: `{RUN_CHECK_COMMAND_PRIMARY}`")));
    }

    Some(Ok(()))
}

fn parse_run_check_here_command(input: &str) -> Option<Result<()>> {
    let mut parts = input.split_whitespace();
    let command = parts.next()?.to_ascii_lowercase();
    if command != RUN_CHECK_HERE_COMMAND_PRIMARY && command != RUN_CHECK_HERE_COMMAND_ALIAS {
        return None;
    }

    if parts.next().is_some() {
        return Some(Err(anyhow::anyhow!(
            "Usage: `{RUN_CHECK_HERE_COMMAND_PRIMARY}`"
        )));
    }

    Some(Ok(()))
}

fn parse_test_review_thread_command(input: &str) -> Option<Result<ReviewThreadTestTarget>> {
    let mut parts = input.split_whitespace();
    let command = parts.next()?.to_ascii_lowercase();
    if command != TEST_REVIEW_THREAD_COMMAND_PRIMARY && command != TEST_REVIEW_THREAD_COMMAND_ALIAS
    {
        return None;
    }

    let Some(target) = parts.next() else {
        return Some(Err(anyhow::anyhow!(
            "Usage: `{TEST_REVIEW_THREAD_COMMAND_PRIMARY} <wynn-username|discord-user-id>`"
        )));
    };
    if parts.next().is_some() {
        return Some(Err(anyhow::anyhow!(
            "Usage: `{TEST_REVIEW_THREAD_COMMAND_PRIMARY} <wynn-username|discord-user-id>`"
        )));
    }

    let target = target.trim();
    if target.is_empty() {
        return Some(Err(anyhow::anyhow!(
            "Usage: `{TEST_REVIEW_THREAD_COMMAND_PRIMARY} <wynn-username|discord-user-id>`"
        )));
    }

    Some(Ok(parse_review_thread_test_target(target)))
}

fn parse_player_stats_page(raw: Option<&str>) -> Result<usize> {
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(1);
    };

    let page = raw
        .parse::<usize>()
        .with_context(|| format!("page must be a number from 1 to {}", activity_chart::PLAYER_STATS_PAGE_COUNT))?;
    if !(1..=activity_chart::PLAYER_STATS_PAGE_COUNT).contains(&page) {
        anyhow::bail!(
            "page must be a number from 1 to {}",
            activity_chart::PLAYER_STATS_PAGE_COUNT
        );
    }
    Ok(page)
}

fn parse_player_stats_command(input: &str) -> Option<Result<PlayerStatsCommandRequest>> {
    let mut parts = input.split_whitespace();
    let command = parts.next()?.to_ascii_lowercase();
    if command != PLAYER_STATS_COMMAND_PRIMARY && command != PLAYER_STATS_COMMAND_ALIAS {
        return None;
    }

    let Some(username) = parts.next() else {
        return Some(Err(anyhow::anyhow!(
            "Usage: `{PLAYER_STATS_COMMAND_PRIMARY} <wynn-username> [page]`"
        )));
    };
    let username = username.trim();
    if !is_minecraft_username_candidate(username) {
        return Some(Err(anyhow::anyhow!(
            "Usage: `{PLAYER_STATS_COMMAND_PRIMARY} <wynn-username> [page]`"
        )));
    }

    let page = match parse_player_stats_page(parts.next()) {
        Ok(page) => page,
        Err(err) => return Some(Err(err)),
    };

    if parts.next().is_some() {
        return Some(Err(anyhow::anyhow!(
            "Usage: `{PLAYER_STATS_COMMAND_PRIMARY} <wynn-username> [page]`"
        )));
    }

    Some(Ok(PlayerStatsCommandRequest {
        username: username.to_string(),
        page,
    }))
}

fn build_player_stats_component_id(username: &str, page: usize) -> String {
    format!("{PLAYER_STATS_COMPONENT_PREFIX}:{page}:{}", username.trim())
}

fn parse_player_stats_component_id(raw: &str) -> Option<Result<PlayerStatsComponentRequest>> {
    let mut parts = raw.splitn(3, ':');
    let prefix = parts.next()?;
    if prefix != PLAYER_STATS_COMPONENT_PREFIX {
        return None;
    }

    let page = match parse_player_stats_page(parts.next()) {
        Ok(page) => page,
        Err(err) => return Some(Err(err)),
    };
    let username = parts.next().unwrap_or("").trim();
    if !is_minecraft_username_candidate(username) {
        return Some(Err(anyhow::anyhow!(
            "invalid player stats button payload: username is missing or malformed"
        )));
    }

    Some(Ok(PlayerStatsComponentRequest {
        username: username.to_string(),
        page,
    }))
}

fn player_stats_button_label(page: activity_chart::PlayerStatsPage) -> &'static str {
    match page {
        activity_chart::PlayerStatsPage::GuildActivity => "1 Guild",
        activity_chart::PlayerStatsPage::Progression => "2 Progress",
        activity_chart::PlayerStatsPage::Collection => "3 Collection",
        activity_chart::PlayerStatsPage::Completions => "4 PvE",
    }
}

fn build_player_stats_components(
    username: &str,
    current_page: activity_chart::PlayerStatsPage,
) -> Vec<CreateActionRow> {
    let mut buttons = Vec::with_capacity(activity_chart::PLAYER_STATS_PAGE_COUNT);

    for page_number in 1..=activity_chart::PLAYER_STATS_PAGE_COUNT {
        let Some(page) = activity_chart::PlayerStatsPage::from_page_number(page_number) else {
            continue;
        };
        buttons.push(
            CreateButton::new(build_player_stats_component_id(username, page_number))
                .label(player_stats_button_label(page))
                .style(if page == current_page {
                    ButtonStyle::Primary
                } else {
                    ButtonStyle::Secondary
                })
                .disabled(page == current_page),
        );
    }

    vec![CreateActionRow::Buttons(buttons)]
}

fn member_has_command_access(member: &Member, required_role_id: Option<RoleId>) -> bool {
    match required_role_id {
        Some(role_id) => member.roles.contains(&role_id),
        None => true,
    }
}

fn format_metric_value(value: Option<i64>) -> String {
    value
        .map(|inner| inner.to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

fn build_day4_alert_embed(
    plain_name: &str,
    cycle_started_at: chrono::DateTime<chrono::Utc>,
    elapsed_days: i64,
    raid_completions: Option<i64>,
    raid_since_join: Option<i64>,
    war_completions: Option<i64>,
    war_since_join: Option<i64>,
    discord_user_id: i64,
) -> CreateEmbed {
    let joined_ts = cycle_started_at.timestamp();
    CreateEmbed::new()
        .title("Recruit Promotion Reminder (Day 4)")
        .color(0xFEE75C)
        .field("Name", format!("`{plain_name}`"), true)
        .field("Days as Recruit", format!("`{elapsed_days}`"), true)
        .field(
            "Guild Raids",
            format!("`{}`", format_metric_value(raid_completions)),
            true,
        )
        .field(
            "Raids Since Guild Join",
            format!("`{}`", format_metric_value(raid_since_join)),
            true,
        )
        .field("Wars", format!("`{}`", format_metric_value(war_completions)), true)
        .field(
            "Wars Since Guild Join",
            format!("`{}`", format_metric_value(war_since_join)),
            true,
        )
        .field(
            "Joined Guild (Wynncraft)",
            format!("<t:{joined_ts}:F> (<t:{joined_ts}:R>)"),
            false,
        )
        .field("Discord User", format!("<@{discord_user_id}>"), true)
        .field("Discord User ID", format!("`{discord_user_id}`"), false)
}

fn build_day7_linkback_embed(
    plain_name: &str,
    cycle_started_at: chrono::DateTime<chrono::Utc>,
    elapsed_days: i64,
    discord_user_id: i64,
    review_reference: &str,
) -> CreateEmbed {
    let joined_ts = cycle_started_at.timestamp();
    CreateEmbed::new()
        .title("Recruit Promotion Escalation (Day 7)")
        .color(0xED4245)
        .field("Name", format!("`{plain_name}`"), true)
        .field("Days as Recruit", format!("`{elapsed_days}`"), true)
        .field(
            "Joined Guild (Wynncraft)",
            format!("<t:{joined_ts}:F> (<t:{joined_ts}:R>)"),
            false,
        )
        .field("Discord User", format!("<@{discord_user_id}>"), true)
        .field("Day 4 Review", review_reference.to_string(), false)
}

fn build_day4_message_url(source_guild_id: i64, channel_id: i64, message_id: i64) -> String {
    format!("https://discord.com/channels/{source_guild_id}/{channel_id}/{message_id}")
}

fn build_review_reference_text(
    source_guild_id: i64,
    review_link: Option<&Day4ReviewLinkRow>,
) -> String {
    match review_link {
        Some(Day4ReviewLinkRow {
            thread_id: Some(thread_id),
            ..
        }) => format!("<#{}>", thread_id),
        Some(row) => build_day4_message_url(source_guild_id, row.channel_id, row.message_id),
        None => "Day 4 review thread not found.".to_string(),
    }
}

fn build_review_thread_name(plain_name: &str) -> String {
    let mut sanitized: String = plain_name
        .chars()
        .map(|ch| match ch {
            '\n' | '\r' | '\t' => ' ',
            _ => ch,
        })
        .collect();
    sanitized.truncate(78);
    let trimmed = sanitized.trim();
    if trimmed.is_empty() {
        "Recruit Review".to_string()
    } else {
        format!("Recruit Review: {trimmed}")
    }
}

fn build_chart_filename(plain_name: &str) -> String {
    let mut slug = plain_name
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>();
    while slug.contains("--") {
        slug = slug.replace("--", "-");
    }
    let slug = slug.trim_matches('-');
    if slug.is_empty() {
        "recruit-activity".to_string()
    } else {
        format!("recruit-activity-{slug}")
    }
}

async fn handle_preview_alert_command(
    ctx: &DiscordContext,
    state: &MonitorState,
    message: &Message,
) -> Result<bool> {
    if message.author.bot {
        return Ok(false);
    }

    let Some(parsed) = parse_preview_command(&message.content) else {
        return Ok(false);
    };

    let kind = match parsed {
        Ok(kind) => kind,
        Err(usage_error) => {
            message
                .channel_id
                .say(&ctx.http, usage_error.to_string())
                .await?;
            return Ok(true);
        }
    };

    let Some(guild_id) = message.guild_id else {
        message
            .channel_id
            .say(
                &ctx.http,
                "This command can only be used inside a server channel.",
            )
            .await?;
        return Ok(true);
    };

    let member = guild_id.member(&ctx.http, message.author.id).await?;
    if !member_has_command_access(&member, state.cfg.command_role_id) {
        let role_hint = state
            .cfg
            .command_role_id
            .map(|role| format!("You need <@&{}> to use this command.", role.get()))
            .unwrap_or_else(|| {
                "You do not have access to this command (DISCORD_COMMAND_ROLE_ID).".to_string()
            });
        message.channel_id.say(&ctx.http, role_hint).await?;
        return Ok(true);
    }

    let preview_name = message
        .author
        .global_name
        .as_deref()
        .unwrap_or(message.author.name.as_str())
        .replace('@', "(at)");
    let cycle_started_at = chrono::Utc::now() - chrono::Duration::days(kind.elapsed_days());
    let preview_user_id = message.author.id.get() as i64;
    let embed = match kind {
        PreviewAlertKind::WarningDay4 => build_day4_alert_embed(
            &preview_name,
            cycle_started_at,
            kind.elapsed_days(),
            None,
            None,
            None,
            None,
            preview_user_id,
        ),
        PreviewAlertKind::EscalationDay7 => build_day7_linkback_embed(
            &preview_name,
            cycle_started_at,
            kind.elapsed_days(),
            preview_user_id,
            "Preview does not create a Day 4 review thread.",
        ),
    };

    message
        .channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .content("_Preview only: no DB write, no role ping._")
                .embed(embed)
                .allowed_mentions(
                    CreateAllowedMentions::new()
                        .all_users(false)
                        .all_roles(false)
                        .everyone(false)
                        .replied_user(false),
                ),
        )
        .await?;

    Ok(true)
}

async fn handle_unhandled_recruits_command(
    ctx: &DiscordContext,
    state: &MonitorState,
    message: &Message,
) -> Result<bool> {
    if message.author.bot {
        return Ok(false);
    }

    let Some(parsed) = parse_unhandled_command(&message.content) else {
        return Ok(false);
    };

    let threshold = match parsed {
        Ok(value) => value,
        Err(usage_error) => {
            message
                .channel_id
                .say(&ctx.http, usage_error.to_string())
                .await?;
            return Ok(true);
        }
    };

    let Some(guild_id) = message.guild_id else {
        message
            .channel_id
            .say(
                &ctx.http,
                "This command can only be used inside a server channel.",
            )
            .await?;
        return Ok(true);
    };

    let member = guild_id.member(&ctx.http, message.author.id).await?;
    if !member_has_command_access(&member, state.cfg.command_role_id) {
        let role_hint = state
            .cfg
            .command_role_id
            .map(|role| format!("You need <@&{}> to use this command.", role.get()))
            .unwrap_or_else(|| {
                "You do not have access to this command (DISCORD_COMMAND_ROLE_ID).".to_string()
            });
        message.channel_id.say(&ctx.http, role_hint).await?;
        return Ok(true);
    }

    let threshold_days = threshold;
    let now = chrono::Utc::now();
    let source_guild_id = state.cfg.source_guild_id.get() as i64;
    let rows: Vec<UnhandledRecruitRow> = sqlx::query_as(
        r#"
        SELECT t.discord_user_id, t.recruit_since, t.wynn_username, t.discord_display_name
        FROM recruit_tracking_state t
        WHERE t.source_guild_id = $1
          AND t.state = 'recruit'
          AND t.recruit_since IS NOT NULL
          AND t.recruit_since <= ($3::timestamptz - ($2::int * interval '1 day'))
          AND NOT EXISTS (
                SELECT 1
                FROM recruit_alert_events e
                WHERE e.source_guild_id = t.source_guild_id
                  AND e.discord_user_id = t.discord_user_id
                  AND e.cycle_started_at = t.recruit_since
                  AND e.threshold_days = $2
          )
        ORDER BY t.recruit_since ASC
        "#,
    )
    .bind(source_guild_id)
    .bind(threshold_days)
    .bind(now)
    .fetch_all(&state.db)
    .await?;

    if rows.is_empty() {
        message
            .channel_id
            .say(
                &ctx.http,
                format!(
                    "No unhandled recruits at or above Day {} in the monitored source guild.",
                    threshold_days
                ),
            )
            .await?;
        return Ok(true);
    }

    let preview_count = rows.len().min(20);
    let mut lines = Vec::with_capacity(preview_count);
    for row in rows.iter().take(preview_count) {
        let name = row
            .wynn_username
            .as_deref()
            .or(row.discord_display_name.as_deref())
            .map(|v| v.replace('@', "(at)"))
            .unwrap_or_else(|| format!("discord-user-{}", row.discord_user_id));
        let elapsed_days = now.signed_duration_since(row.recruit_since).num_days();
        lines.push(format!(
            "• `{name}` — day `{elapsed_days}` — joined <t:{}:R> — id `{}`",
            row.recruit_since.timestamp(),
            row.discord_user_id
        ));
    }
    if rows.len() > preview_count {
        lines.push(format!("…and {} more.", rows.len() - preview_count));
    }

    let embed = CreateEmbed::new()
        .title(format!(
            "Unhandled Recruits (Day {}+) — Source Guild",
            threshold_days
        ))
        .color(0x5865F2)
        .description(lines.join("\n"))
        .footer(serenity::all::CreateEmbedFooter::new(format!(
            "Count: {} • command: {} {}",
            rows.len(),
            UNHANDLED_COMMAND_PRIMARY,
            threshold_days
        )));

    message
        .channel_id
        .send_message(&ctx.http, CreateMessage::new().embed(embed))
        .await?;

    Ok(true)
}

async fn handle_run_check_command(
    ctx: &DiscordContext,
    state: &MonitorState,
    message: &Message,
) -> Result<bool> {
    if message.author.bot {
        return Ok(false);
    }

    let Some(parsed) = parse_run_check_command(&message.content) else {
        return Ok(false);
    };
    if let Err(usage_error) = parsed {
        message
            .channel_id
            .say(&ctx.http, usage_error.to_string())
            .await?;
        return Ok(true);
    }

    let Some(guild_id) = message.guild_id else {
        message
            .channel_id
            .say(
                &ctx.http,
                "This command can only be used inside a server channel.",
            )
            .await?;
        return Ok(true);
    };

    let member = guild_id.member(&ctx.http, message.author.id).await?;
    if !member_has_command_access(&member, state.cfg.command_role_id) {
        let role_hint = state
            .cfg
            .command_role_id
            .map(|role| format!("You need <@&{}> to use this command.", role.get()))
            .unwrap_or_else(|| {
                "You do not have access to this command (DISCORD_COMMAND_ROLE_ID).".to_string()
            });
        message.channel_id.say(&ctx.http, role_hint).await?;
        return Ok(true);
    }

    message
        .channel_id
        .say(
            &ctx.http,
            "Running on-demand recruit check (full sync + alert scan)...",
        )
        .await?;

    if let Err(e) = full_sync_members(&ctx.http, state).await {
        message
            .channel_id
            .say(&ctx.http, format!("On-demand sync failed: {e}"))
            .await?;
        return Ok(true);
    }

    if let Err(e) = scan_and_send_alerts(&ctx.http, state).await {
        message
            .channel_id
            .say(&ctx.http, format!("On-demand alert scan failed: {e}"))
            .await?;
        return Ok(true);
    }

    message
        .channel_id
        .say(
            &ctx.http,
            "On-demand recruit check completed. Alerts were routed to configured destination channels.",
        )
        .await?;

    Ok(true)
}

async fn handle_run_check_here_command(
    ctx: &DiscordContext,
    state: &MonitorState,
    message: &Message,
) -> Result<bool> {
    if message.author.bot {
        return Ok(false);
    }

    let Some(parsed) = parse_run_check_here_command(&message.content) else {
        return Ok(false);
    };
    if let Err(usage_error) = parsed {
        message
            .channel_id
            .say(&ctx.http, usage_error.to_string())
            .await?;
        return Ok(true);
    }

    let Some(guild_id) = message.guild_id else {
        message
            .channel_id
            .say(
                &ctx.http,
                "This command can only be used inside a server channel.",
            )
            .await?;
        return Ok(true);
    };

    let member = guild_id.member(&ctx.http, message.author.id).await?;
    if !member_has_command_access(&member, state.cfg.command_role_id) {
        let role_hint = state
            .cfg
            .command_role_id
            .map(|role| format!("You need <@&{}> to use this command.", role.get()))
            .unwrap_or_else(|| {
                "You do not have access to this command (DISCORD_COMMAND_ROLE_ID).".to_string()
            });
        message.channel_id.say(&ctx.http, role_hint).await?;
        return Ok(true);
    }

    message
        .channel_id
        .say(
            &ctx.http,
            "Running on-demand recruit check in this channel (preview mode: no DB write, no role ping)...",
        )
        .await?;

    if let Err(e) = full_sync_members(&ctx.http, state).await {
        message
            .channel_id
            .say(&ctx.http, format!("On-demand sync failed: {e}"))
            .await?;
        return Ok(true);
    }

    let sent_count = match run_check_here_preview(&ctx.http, state, message.channel_id).await {
        Ok(count) => count,
        Err(e) => {
            message
                .channel_id
                .say(&ctx.http, format!("On-demand check preview failed: {e}"))
                .await?;
            return Ok(true);
        }
    };

    message
        .channel_id
        .say(
            &ctx.http,
            format!(
                "On-demand recruit check completed. Posted {sent_count} due alert preview(s) in this channel."
            ),
        )
        .await?;

    Ok(true)
}

async fn handle_test_review_thread_command(
    ctx: &DiscordContext,
    state: &MonitorState,
    message: &Message,
) -> Result<bool> {
    if message.author.bot {
        return Ok(false);
    }

    let Some(parsed) = parse_test_review_thread_command(&message.content) else {
        return Ok(false);
    };
    let target = match parsed {
        Ok(target) => target,
        Err(usage_error) => {
            message
                .channel_id
                .say(&ctx.http, usage_error.to_string())
                .await?;
            return Ok(true);
        }
    };

    let Some(guild_id) = message.guild_id else {
        message
            .channel_id
            .say(
                &ctx.http,
                "This command can only be used inside a server channel.",
            )
            .await?;
        return Ok(true);
    };

    let member = guild_id.member(&ctx.http, message.author.id).await?;
    if !member_has_command_access(&member, state.cfg.command_role_id) {
        let role_hint = state
            .cfg
            .command_role_id
            .map(|role| format!("You need <@&{}> to use this command.", role.get()))
            .unwrap_or_else(|| {
                "You do not have access to this command (DISCORD_COMMAND_ROLE_ID).".to_string()
            });
        message.channel_id.say(&ctx.http, role_hint).await?;
        return Ok(true);
    }

    message
        .channel_id
        .say(
            &ctx.http,
            "Creating a manual Day 4 review thread test in this channel...",
        )
        .await?;

    match create_test_review_thread(&ctx.http, state, message.channel_id, &target).await {
        Ok(success_message) => {
            message.channel_id.say(&ctx.http, success_message).await?;
        }
        Err(err) => {
            message
                .channel_id
                .say(&ctx.http, format!("Test review thread failed: {err}"))
                .await?;
        }
    }

    Ok(true)
}

async fn handle_player_stats_command(
    ctx: &DiscordContext,
    state: &MonitorState,
    message: &Message,
) -> Result<bool> {
    if message.author.bot {
        return Ok(false);
    }

    let Some(parsed) = parse_player_stats_command(&message.content) else {
        return Ok(false);
    };
    let request = match parsed {
        Ok(request) => request,
        Err(usage_error) => {
            message
                .channel_id
                .say(&ctx.http, usage_error.to_string())
                .await?;
            return Ok(true);
        }
    };

    let Some(guild_id) = message.guild_id else {
        message
            .channel_id
            .say(
                &ctx.http,
                "This command can only be used inside a server channel.",
            )
            .await?;
        return Ok(true);
    };

    let member = guild_id.member(&ctx.http, message.author.id).await?;
    if !member_has_command_access(&member, state.cfg.command_role_id) {
        let role_hint = state
            .cfg
            .command_role_id
            .map(|role| format!("You need <@&{}> to use this command.", role.get()))
            .unwrap_or_else(|| {
                "You do not have access to this command (DISCORD_COMMAND_ROLE_ID).".to_string()
            });
        message.channel_id.say(&ctx.http, role_hint).await?;
        return Ok(true);
    }

    let status_message = message
        .channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new().content(format!(
                "Rendering player stats for `{}` (page {}/{})...",
                request.username,
                request.page,
                activity_chart::PLAYER_STATS_PAGE_COUNT
            )),
        )
        .await?;

    match render_player_stats_message_payload(state, &request.username, request.page).await {
        Ok(payload) => {
            message
                .channel_id
                .edit_message(&ctx.http, status_message.id, payload.into_edit_message())
                .await?;
        }
        Err(err) => {
            message
                .channel_id
                .edit_message(
                    &ctx.http,
                    status_message.id,
                    EditMessage::new().content(format!("Player stats chart failed: {err}")),
                )
                .await?;
        }
    }

    Ok(true)
}

async fn handle_notification_role_command(
    ctx: &DiscordContext,
    state: &MonitorState,
    message: &Message,
) -> Result<bool> {
    if message.author.bot {
        return Ok(false);
    }

    let Some(parsed) = parse_notification_role_command(&message.content) else {
        return Ok(false);
    };

    let action = match parsed {
        Ok(action) => action,
        Err(usage_error) => {
            message
                .channel_id
                .say(&ctx.http, usage_error.to_string())
                .await?;
            return Ok(true);
        }
    };

    let Some(guild_id) = message.guild_id else {
        message
            .channel_id
            .say(
                &ctx.http,
                "This command can only be used inside a server channel.",
            )
            .await?;
        return Ok(true);
    };

    let Some(role_id) = state.cfg.reminder_notify_role_id else {
        message
            .channel_id
            .say(
                &ctx.http,
                "Reminder role signup is disabled right now (DISCORD_REMINDER_NOTIFY_ROLE_ID is unset).",
            )
            .await?;
        return Ok(true);
    };

    let member = guild_id.member(&ctx.http, message.author.id).await?;
    let has_role = member.roles.contains(&role_id);

    let response = match action {
        NotificationRoleCommandAction::Status => {
            if has_role {
                format!(
                    "You are subscribed to reminder notifications for <@&{}>.",
                    role_id.get()
                )
            } else {
                format!(
                    "You are not subscribed to reminder notifications for <@&{}>.",
                    role_id.get()
                )
            }
        }
        NotificationRoleCommandAction::Subscribe => {
            if has_role {
                format!("You already have <@&{}>.", role_id.get())
            } else {
                match member.add_role(&ctx.http, role_id).await {
                    Ok(_) => format!("Subscribed. You now have <@&{}>.", role_id.get()),
                    Err(e) => {
                        tracing::warn!(
                            "Failed to add reminder notify role {} in guild {}: {}",
                            role_id,
                            guild_id,
                            e
                        );
                        "I couldn't add that role. Check bot role hierarchy and `Manage Roles` permission."
                            .to_string()
                    }
                }
            }
        }
        NotificationRoleCommandAction::Unsubscribe => {
            if !has_role {
                format!("You do not currently have <@&{}>.", role_id.get())
            } else {
                match member.remove_role(&ctx.http, role_id).await {
                    Ok(_) => format!("Unsubscribed. Removed <@&{}>.", role_id.get()),
                    Err(e) => {
                        tracing::warn!(
                            "Failed to remove reminder notify role {} in guild {}: {}",
                            role_id,
                            guild_id,
                            e
                        );
                        "I couldn't remove that role. Check bot role hierarchy and `Manage Roles` permission."
                            .to_string()
                    }
                }
            }
        }
        NotificationRoleCommandAction::Toggle => {
            if has_role {
                match member.remove_role(&ctx.http, role_id).await {
                    Ok(_) => format!("Unsubscribed. Removed <@&{}>.", role_id.get()),
                    Err(e) => {
                        tracing::warn!(
                            "Failed to remove reminder notify role {} in guild {}: {}",
                            role_id,
                            guild_id,
                            e
                        );
                        "I couldn't remove that role. Check bot role hierarchy and `Manage Roles` permission."
                            .to_string()
                    }
                }
            } else {
                match member.add_role(&ctx.http, role_id).await {
                    Ok(_) => format!("Subscribed. You now have <@&{}>.", role_id.get()),
                    Err(e) => {
                        tracing::warn!(
                            "Failed to add reminder notify role {} in guild {}: {}",
                            role_id,
                            guild_id,
                            e
                        );
                        "I couldn't add that role. Check bot role hierarchy and `Manage Roles` permission."
                            .to_string()
                    }
                }
            }
        }
    };

    message.channel_id.say(&ctx.http, response).await?;
    Ok(true)
}

async fn scan_and_send_alerts(http: &serenity::http::Http, state: &MonitorState) -> Result<()> {
    let locked: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock($1)")
        .bind(ADVISORY_LOCK_KEY)
        .fetch_one(&state.db)
        .await?;

    if !locked {
        return Ok(());
    }

    let result = scan_and_send_alerts_inner(http, state).await;

    let _ = sqlx::query_scalar::<_, bool>("SELECT pg_advisory_unlock($1)")
        .bind(ADVISORY_LOCK_KEY)
        .fetch_one(&state.db)
        .await;

    result
}

async fn scan_and_send_alerts_inner(
    http: &serenity::http::Http,
    state: &MonitorState,
) -> Result<()> {
    let source_guild_id = state.cfg.source_guild_id.get() as i64;
    let candidates =
        fetch_recruit_alert_candidates(&state.db, &state.activity_db, source_guild_id).await?;

    let now = chrono::Utc::now();

    for candidate in candidates {
        let elapsed = now.signed_duration_since(candidate.recruit_since);

        if elapsed.num_hours() >= HOURS_BEFORE_WARNING {
            maybe_send_threshold_alert(
                http,
                &state.db,
                &state.activity_db,
                &state.cfg,
                source_guild_id,
                candidate.discord_user_id,
                candidate.recruit_since,
                candidate.wynn_username.as_deref(),
                candidate.discord_display_name.as_deref(),
                candidate.raid_completions,
                candidate.raid_since_join,
                candidate.war_completions,
                candidate.war_since_join,
                4,
                "WARNING",
                elapsed.num_days(),
            )
            .await?;
        }

        if elapsed.num_hours() >= HOURS_BEFORE_ESCALATION {
            maybe_send_threshold_alert(
                http,
                &state.db,
                &state.activity_db,
                &state.cfg,
                source_guild_id,
                candidate.discord_user_id,
                candidate.recruit_since,
                candidate.wynn_username.as_deref(),
                candidate.discord_display_name.as_deref(),
                candidate.raid_completions,
                candidate.raid_since_join,
                candidate.war_completions,
                candidate.war_since_join,
                7,
                "ESCALATION",
                elapsed.num_days(),
            )
            .await?;
        }
    }

    Ok(())
}

async fn fetch_recruit_alert_candidates(
    db: &PgPool,
    activity_db: &PgPool,
    source_guild_id: i64,
) -> Result<Vec<RecruitAlertCandidate>> {
    if let Err(e) = hydrate_missing_raid_baselines(db, activity_db, source_guild_id).await {
        tracing::warn!(
            "Failed to hydrate guild raid baselines before candidate fetch for guild {}: {}",
            source_guild_id,
            e
        );
    }

    let candidate_rows: Vec<RecruitAlertCandidateRow> = sqlx::query_as(
        r#"
        SELECT discord_user_id,
               recruit_since,
               wynn_username,
               discord_display_name
        FROM recruit_tracking_state
        WHERE source_guild_id = $1
          AND state = 'recruit'
          AND recruit_since IS NOT NULL
        "#,
    )
    .bind(source_guild_id)
    .fetch_all(db)
    .await?;

    let generated_at = chrono::Utc::now();
    let mut candidates = Vec::with_capacity(candidate_rows.len());

    for row in candidate_rows {
        let mut candidate = RecruitAlertCandidate {
            discord_user_id: row.discord_user_id,
            recruit_since: row.recruit_since,
            wynn_username: row.wynn_username,
            discord_display_name: row.discord_display_name,
            raid_completions: None,
            raid_since_join: None,
            war_completions: None,
            war_since_join: None,
        };

        if let Some(username) = candidate
            .wynn_username
            .as_deref()
            .map(str::trim)
            .filter(|username| !username.is_empty())
        {
            let display_name = candidate
                .discord_display_name
                .as_deref()
                .unwrap_or(username);
            match activity_chart::build_activity_report(
                activity_db,
                username,
                display_name,
                candidate.recruit_since,
                generated_at,
            )
            .await
            {
                Ok(report) => {
                    candidate.raid_completions = report.raids.current_total;
                    candidate.raid_since_join = report.raids.since_join_total;
                    candidate.war_completions = report.wars.current_total;
                    candidate.war_since_join = report.wars.since_join_total;
                }
                Err(err) => {
                    tracing::warn!(
                        "Failed to build reminder activity report for {} (guild={}, user={}): {}",
                        username,
                        source_guild_id,
                        candidate.discord_user_id,
                        err
                    );
                }
            }
        }

        candidates.push(candidate);
    }

    Ok(candidates)
}

fn select_review_thread_test_candidate(
    candidates: Vec<RecruitAlertCandidate>,
    target: &ReviewThreadTestTarget,
) -> Result<RecruitAlertCandidate> {
    match target {
        ReviewThreadTestTarget::DiscordUserId(discord_user_id) => candidates
            .into_iter()
            .find(|candidate| candidate.discord_user_id == *discord_user_id)
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "No active tracked recruit matched Discord user ID `{discord_user_id}`."
                )
            }),
        ReviewThreadTestTarget::WynnUsername(username) => {
            let mut matches = candidates
                .into_iter()
                .filter(|candidate| {
                    candidate
                        .wynn_username
                        .as_deref()
                        .map(|value| value.eq_ignore_ascii_case(username))
                        .unwrap_or(false)
                })
                .collect::<Vec<_>>();

            match matches.len() {
                0 => Err(anyhow::anyhow!(
                    "No active tracked recruit matched Wynn username `{username}`."
                )),
                1 => Ok(matches.remove(0)),
                _ => {
                    let ids = matches
                        .into_iter()
                        .map(|candidate| format!("`{}`", candidate.discord_user_id))
                        .collect::<Vec<_>>()
                        .join(", ");
                    Err(anyhow::anyhow!(
                        "Multiple active recruits matched `{username}`. Re-run the command with one of these Discord user IDs: {ids}"
                    ))
                }
            }
        }
    }
}

async fn create_test_review_thread(
    http: &serenity::http::Http,
    state: &MonitorState,
    channel_id: ChannelId,
    target: &ReviewThreadTestTarget,
) -> Result<String> {
    let source_guild_id = state.cfg.source_guild_id.get() as i64;
    let candidates =
        fetch_recruit_alert_candidates(&state.db, &state.activity_db, source_guild_id).await?;
    let candidate = select_review_thread_test_candidate(candidates, target)?;

    let plain_name = candidate
        .wynn_username
        .as_deref()
        .or(candidate.discord_display_name.as_deref())
        .map(|name| name.replace('@', "(at)"))
        .unwrap_or_else(|| format!("discord-user-{}", candidate.discord_user_id));
    let elapsed_days = chrono::Utc::now()
        .signed_duration_since(candidate.recruit_since)
        .num_days()
        .max(0);
    let embed = build_day4_alert_embed(
        &plain_name,
        candidate.recruit_since,
        elapsed_days,
        candidate.raid_completions,
        candidate.raid_since_join,
        candidate.war_completions,
        candidate.war_since_join,
        candidate.discord_user_id,
    );

    let message = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .content("_Manual Day 4 review thread test: no alert event was recorded._")
                .embed(embed)
                .allowed_mentions(
                    CreateAllowedMentions::new()
                        .all_users(false)
                        .all_roles(false)
                        .everyone(false)
                        .replied_user(false),
                ),
        )
        .await
        .context("failed to send manual test reminder message")?;

    let thread_id = create_day4_review_thread(http, channel_id, message.id, &plain_name)
        .await
        .ok_or_else(|| anyhow::anyhow!("failed to create the Day 4 review thread"))?;

    post_day4_review_thread_content(
        http,
        &state.activity_db,
        thread_id,
        &plain_name,
        candidate.wynn_username.as_deref(),
        candidate.recruit_since,
    )
    .await?;

    Ok(format!(
        "Created a test Day 4 review thread for `{plain_name}`: <#{}>",
        thread_id.get()
    ))
}

async fn render_player_stats_message_payload(
    state: &MonitorState,
    username: &str,
    page: usize,
) -> Result<PlayerStatsMessagePayload> {
    let Some(page) = activity_chart::PlayerStatsPage::from_page_number(page) else {
        anyhow::bail!(
            "page must be a number from 1 to {}",
            activity_chart::PLAYER_STATS_PAGE_COUNT
        );
    };

    let report = activity_chart::build_player_stats_page_report(
        &state.activity_db,
        username,
        username,
        chrono::Utc::now(),
        page,
    )
    .await?;

    if !report.has_any_chart_data() {
        anyhow::bail!("{}", report.unavailable_text());
    }

    let filename = format!(
        "{}-page-{}.png",
        build_chart_filename(username),
        report.page_number()
    );
    let png = activity_chart::render_player_stats_page(&report)?;

    Ok(PlayerStatsMessagePayload {
        content: report.summary_text(),
        filename,
        png,
        components: build_player_stats_components(username, report.page),
    })
}

async fn run_check_here_preview(
    http: &serenity::http::Http,
    state: &MonitorState,
    channel_id: ChannelId,
) -> Result<usize> {
    let source_guild_id = state.cfg.source_guild_id.get() as i64;
    let candidates =
        fetch_recruit_alert_candidates(&state.db, &state.activity_db, source_guild_id).await?;
    let now = chrono::Utc::now();
    let mut sent_count = 0usize;

    for candidate in candidates {
        let elapsed = now.signed_duration_since(candidate.recruit_since);
        let plain_name = candidate
            .wynn_username
            .as_deref()
            .or(candidate.discord_display_name.as_deref())
            .map(|name| name.replace('@', "(at)"))
            .unwrap_or_else(|| format!("discord-user-{}", candidate.discord_user_id));

        if elapsed.num_hours() >= HOURS_BEFORE_WARNING {
            let embed = build_day4_alert_embed(
                &plain_name,
                candidate.recruit_since,
                elapsed.num_days(),
                candidate.raid_completions,
                candidate.raid_since_join,
                candidate.war_completions,
                candidate.war_since_join,
                candidate.discord_user_id,
            );
            channel_id
                .send_message(
                    http,
                    CreateMessage::new().embed(embed).allowed_mentions(
                        CreateAllowedMentions::new()
                            .all_users(false)
                            .all_roles(false)
                            .everyone(false)
                            .replied_user(false),
                    ),
                )
                .await
                .context("failed to send WARNING preview alert")?;
            sent_count += 1;
        }

        if elapsed.num_hours() >= HOURS_BEFORE_ESCALATION {
            let embed = build_day7_linkback_embed(
                &plain_name,
                candidate.recruit_since,
                elapsed.num_days(),
                candidate.discord_user_id,
                "Preview does not create a Day 4 review thread.",
            );
            channel_id
                .send_message(
                    http,
                    CreateMessage::new().embed(embed).allowed_mentions(
                        CreateAllowedMentions::new()
                            .all_users(false)
                            .all_roles(false)
                            .everyone(false)
                            .replied_user(false),
                    ),
                )
                .await
                .context("failed to send ESCALATION preview alert")?;
            sent_count += 1;
        }
    }

    Ok(sent_count)
}

async fn fetch_day4_review_link(
    db: &PgPool,
    source_guild_id: i64,
    discord_user_id: i64,
    cycle_started_at: chrono::DateTime<chrono::Utc>,
) -> Result<Option<Day4ReviewLinkRow>> {
    let row = sqlx::query_as(
        r#"
        SELECT channel_id, message_id, thread_id
        FROM recruit_alert_events
        WHERE source_guild_id = $1
          AND discord_user_id = $2
          AND cycle_started_at = $3
          AND threshold_days = 4
        ORDER BY sent_at ASC
        LIMIT 1
        "#,
    )
    .bind(source_guild_id)
    .bind(discord_user_id)
    .bind(cycle_started_at)
    .fetch_optional(db)
    .await?;

    Ok(row)
}

async fn create_day4_review_thread(
    http: &serenity::http::Http,
    channel_id: ChannelId,
    message_id: serenity::all::MessageId,
    plain_name: &str,
) -> Option<ChannelId> {
    let thread_name = build_review_thread_name(plain_name);
    for duration in [
        AutoArchiveDuration::OneWeek,
        AutoArchiveDuration::ThreeDays,
        AutoArchiveDuration::OneDay,
    ] {
        let builder = CreateThread::new(thread_name.clone()).auto_archive_duration(duration);
        match channel_id
            .create_thread_from_message(http, message_id, builder)
            .await
        {
            Ok(thread) => return Some(thread.id),
            Err(err) => {
                tracing::warn!(
                    "Failed to create Day 4 review thread with archive duration {:?}: {}",
                    duration,
                    err
                );
            }
        }
    }

    None
}

async fn post_day4_review_thread_content(
    http: &serenity::http::Http,
    activity_db: &PgPool,
    thread_id: ChannelId,
    plain_name: &str,
    wynn_username: Option<&str>,
    cycle_started_at: chrono::DateTime<chrono::Utc>,
) -> Result<()> {
    let allowed_mentions = CreateAllowedMentions::new()
        .all_users(false)
        .all_roles(false)
        .everyone(false)
        .replied_user(false);

    let Some(wynn_username) = wynn_username else {
        thread_id
            .send_message(
                http,
                CreateMessage::new()
                    .content(format!(
                        "Activity since recruit join is unavailable for `{plain_name}` right now.\nReason: no matched Wynn username was found for this recruit."
                    ))
                    .allowed_mentions(allowed_mentions),
            )
            .await
            .context("failed to send Day 4 review thread fallback message")?;
        return Ok(());
    };

    match activity_chart::build_activity_report(
        activity_db,
        wynn_username,
        plain_name,
        cycle_started_at,
        chrono::Utc::now(),
    )
    .await
    {
        Ok(report) if report.has_any_chart_data() => {
            let filename = format!("{}.png", build_chart_filename(plain_name));
            match activity_chart::render_combined_chart(&report) {
                Ok(chart_png) => {
                    thread_id
                        .send_message(
                            http,
                            CreateMessage::new()
                                .content(report.summary_text())
                                .add_file(CreateAttachment::bytes(chart_png, filename))
                                .allowed_mentions(allowed_mentions),
                        )
                        .await
                        .context("failed to send Day 4 review chart message")?;
                }
                Err(err) => {
                    tracing::warn!(
                        "Failed to render recruit activity chart for {}: {}",
                        wynn_username,
                        err
                    );
                    thread_id
                        .send_message(
                            http,
                            CreateMessage::new()
                                .content(report.unavailable_text())
                                .allowed_mentions(allowed_mentions),
                        )
                        .await
                        .context("failed to send Day 4 review chart fallback")?;
                }
            }
        }
        Ok(report) => {
            thread_id
                .send_message(
                    http,
                    CreateMessage::new()
                        .content(report.unavailable_text())
                        .allowed_mentions(allowed_mentions),
                )
                .await
                .context("failed to send Day 4 review unavailable message")?;
        }
        Err(err) => {
            tracing::warn!(
                "Failed to build recruit activity report for {}: {}",
                wynn_username,
                err
            );
            thread_id
                .send_message(
                    http,
                    CreateMessage::new()
                        .content(format!(
                            "Activity since recruit join is unavailable for `{plain_name}` right now.\nReason: the bot could not build the chart data from stored player history."
                        ))
                        .allowed_mentions(allowed_mentions),
                )
                .await
                .context("failed to send Day 4 review error message")?;
        }
    }

    Ok(())
}

async fn maybe_send_threshold_alert(
    http: &serenity::http::Http,
    db: &PgPool,
    activity_db: &PgPool,
    cfg: &MonitorConfig,
    source_guild_id: i64,
    discord_user_id: i64,
    cycle_started_at: chrono::DateTime<chrono::Utc>,
    wynn_username: Option<&str>,
    discord_display_name: Option<&str>,
    raid_completions: Option<i64>,
    raid_since_join: Option<i64>,
    war_completions: Option<i64>,
    war_since_join: Option<i64>,
    threshold_days: i32,
    label: &str,
    elapsed_days: i64,
) -> Result<()> {
    let destinations = cfg.resolve_alert_destinations(threshold_days);
    if destinations.is_empty() {
        tracing::warn!(
            "No destinations configured for Day {} alert (guild={}, user={})",
            threshold_days,
            source_guild_id,
            discord_user_id
        );
        return Ok(());
    }

    let plain_name = wynn_username
        .or(discord_display_name)
        .map(|name| name.replace('@', "(at)"))
        .unwrap_or_else(|| format!("discord-user-{discord_user_id}"));
    for channel_id in destinations {
        let exists: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS(
                SELECT 1
                FROM recruit_alert_events
                WHERE source_guild_id = $1
                  AND discord_user_id = $2
                  AND cycle_started_at = $3
                  AND threshold_days = $4
                  AND channel_id = $5
            )
            "#,
        )
        .bind(source_guild_id)
        .bind(discord_user_id)
        .bind(cycle_started_at)
        .bind(threshold_days)
        .bind(channel_id.get() as i64)
        .fetch_one(db)
        .await?;

        if exists {
            continue;
        }

        let review_link = if threshold_days == 7 {
            fetch_day4_review_link(db, source_guild_id, discord_user_id, cycle_started_at).await?
        } else {
            None
        };
        let embed = if threshold_days == 4 {
            build_day4_alert_embed(
                &plain_name,
                cycle_started_at,
                elapsed_days,
                raid_completions,
                raid_since_join,
                war_completions,
                war_since_join,
                discord_user_id,
            )
        } else {
            build_day7_linkback_embed(
                &plain_name,
                cycle_started_at,
                elapsed_days,
                discord_user_id,
                &build_review_reference_text(source_guild_id, review_link.as_ref()),
            )
        };
        let mut outbound = CreateMessage::new().embed(embed);
        let mut allowed_mentions = CreateAllowedMentions::new()
            .all_users(false)
            .all_roles(false)
            .everyone(false)
            .replied_user(false);
        if threshold_days == 4 {
            if let Some(role_id) = cfg.reminder_notify_role_id {
                let day_channel_for_threshold = cfg.day_channel_for_threshold(threshold_days);
                let should_ping_role = day_channel_for_threshold.is_none()
                    || day_channel_for_threshold == Some(channel_id);
                if should_ping_role {
                    outbound = outbound.content(format!("<@&{}>", role_id.get()));
                    allowed_mentions = allowed_mentions.roles([role_id]);
                }
            }
        }
        outbound = outbound.allowed_mentions(allowed_mentions);

        let message = channel_id
            .send_message(http, outbound)
            .await
            .with_context(|| format!("failed to send {label} alert"))?;

        let thread_id = if threshold_days == 4 {
            let thread_id =
                create_day4_review_thread(http, channel_id, message.id, &plain_name).await;
            if let Some(thread_id) = thread_id {
                if let Err(err) = post_day4_review_thread_content(
                    http,
                    activity_db,
                    thread_id,
                    &plain_name,
                    wynn_username,
                    cycle_started_at,
                )
                .await
                {
                    tracing::warn!(
                        "Failed to populate Day 4 review thread for {} (thread={}): {}",
                        plain_name,
                        thread_id,
                        err
                    );
                }
            }
            thread_id
        } else {
            None
        };

        sqlx::query(
            r#"
            INSERT INTO recruit_alert_events (
                source_guild_id,
                discord_user_id,
                cycle_started_at,
                threshold_days,
                channel_id,
                message_id,
                thread_id
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (source_guild_id, discord_user_id, cycle_started_at, threshold_days, channel_id)
            DO NOTHING
            "#,
        )
        .bind(source_guild_id)
        .bind(discord_user_id)
        .bind(cycle_started_at)
        .bind(threshold_days)
        .bind(channel_id.get() as i64)
        .bind(message.id.get() as i64)
        .bind(thread_id.map(|value| value.get() as i64))
        .execute(db)
        .await?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        Day4ReviewLinkRow, PlayerStatsCommandRequest, PlayerStatsComponentRequest,
        ReviewThreadTestTarget, build_player_stats_component_id, build_review_reference_text,
        exact_name_candidates, normalized_name_candidates, parse_discord_user_id_like,
        parse_player_stats_command, parse_player_stats_component_id,
        parse_test_review_thread_command, resolve_recruit_since,
    };
    use chrono::TimeZone;

    #[test]
    fn exact_name_candidates_prioritize_real_username_over_role_labels() {
        let candidates = exact_name_candidates("[SEQ] PlazmaVolt / Recruit");

        assert_eq!(candidates.first().map(String::as_str), Some("PlazmaVolt"));
        assert!(!candidates.iter().any(|candidate| candidate.eq_ignore_ascii_case("Recruit")));
        assert!(!candidates.iter().any(|candidate| candidate.eq_ignore_ascii_case("SEQ")));
    }

    #[test]
    fn normalized_name_candidates_keep_compound_igns_together() {
        let candidates = normalized_name_candidates("Plazma Volt");

        assert_eq!(candidates, vec!["plazmavolt".to_string()]);
    }

    #[test]
    fn resolve_recruit_since_marks_rejoin_for_newer_hint() {
        let existing = chrono::Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
        let newer_hint = chrono::Utc.with_ymd_and_hms(2026, 2, 1, 0, 0, 0).unwrap();
        let (resolved, is_new_cycle) = resolve_recruit_since(Some(existing), Some(newer_hint));
        assert_eq!(resolved, Some(newer_hint));
        assert!(is_new_cycle);
    }

    #[test]
    fn resolve_recruit_since_keeps_existing_for_unchanged_or_older_hint() {
        let existing = chrono::Utc.with_ymd_and_hms(2026, 2, 1, 0, 0, 0).unwrap();
        let older_hint = chrono::Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();

        let (resolved_older, is_new_cycle_older) =
            resolve_recruit_since(Some(existing), Some(older_hint));
        assert_eq!(resolved_older, Some(existing));
        assert!(!is_new_cycle_older);

        let (resolved_same, is_new_cycle_same) =
            resolve_recruit_since(Some(existing), Some(existing));
        assert_eq!(resolved_same, Some(existing));
        assert!(!is_new_cycle_same);
    }

    #[test]
    fn build_review_reference_prefers_thread_mention_when_thread_exists() {
        let reference = build_review_reference_text(
            123,
            Some(&Day4ReviewLinkRow {
                channel_id: 456,
                message_id: 789,
                thread_id: Some(321),
            }),
        );

        assert_eq!(reference, "<#321>");
    }

    #[test]
    fn build_review_reference_falls_back_to_message_link() {
        let reference = build_review_reference_text(
            123,
            Some(&Day4ReviewLinkRow {
                channel_id: 456,
                message_id: 789,
                thread_id: None,
            }),
        );

        assert_eq!(reference, "https://discord.com/channels/123/456/789");
    }

    #[test]
    fn parse_discord_user_id_like_accepts_mentions_and_raw_ids() {
        assert_eq!(parse_discord_user_id_like("345323761609736192"), Some(345323761609736192));
        assert_eq!(
            parse_discord_user_id_like("<@345323761609736192>"),
            Some(345323761609736192)
        );
        assert_eq!(
            parse_discord_user_id_like("<@!345323761609736192>"),
            Some(345323761609736192)
        );
        assert_eq!(parse_discord_user_id_like("PlazmaVolt"), None);
    }

    #[test]
    fn parse_test_review_thread_command_parses_username_and_id_targets() {
        let username_target = parse_test_review_thread_command("!test-review-thread PlazmaVolt")
            .unwrap()
            .unwrap();
        assert_eq!(
            username_target,
            ReviewThreadTestTarget::WynnUsername("PlazmaVolt".to_string())
        );

        let id_target = parse_test_review_thread_command("!test-thread 345323761609736192")
            .unwrap()
            .unwrap();
        assert_eq!(
            id_target,
            ReviewThreadTestTarget::DiscordUserId(345323761609736192)
        );
    }

    #[test]
    fn parse_test_review_thread_command_requires_target() {
        let error = parse_test_review_thread_command("!test-review-thread")
            .unwrap()
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("!test-review-thread <wynn-username|discord-user-id>")
        );
    }

    #[test]
    fn parse_player_stats_command_supports_optional_page() {
        let parsed = parse_player_stats_command("!player-stats PlazmaVolt 3")
            .unwrap()
            .unwrap();
        assert_eq!(
            parsed,
            PlayerStatsCommandRequest {
                username: "PlazmaVolt".to_string(),
                page: 3,
            }
        );

        let default_page = parse_player_stats_command("!stats PlazmaVolt")
            .unwrap()
            .unwrap();
        assert_eq!(
            default_page,
            PlayerStatsCommandRequest {
                username: "PlazmaVolt".to_string(),
                page: 1,
            }
        );
    }

    #[test]
    fn parse_player_stats_command_rejects_invalid_page() {
        let error = parse_player_stats_command("!player-stats PlazmaVolt 99")
            .unwrap()
            .unwrap_err();
        assert!(error.to_string().contains("page must be a number"));
    }

    #[test]
    fn player_stats_component_id_round_trips() {
        let custom_id = build_player_stats_component_id("PlazmaVolt", 3);
        let parsed = parse_player_stats_component_id(&custom_id)
            .unwrap()
            .unwrap();

        assert_eq!(
            parsed,
            PlayerStatsComponentRequest {
                username: "PlazmaVolt".to_string(),
                page: 3,
            }
        );
    }

    #[test]
    fn player_stats_component_id_rejects_bad_payloads() {
        let error = parse_player_stats_component_id("player-stats-page:99:PlazmaVolt")
            .unwrap()
            .unwrap_err();
        assert!(error.to_string().contains("page must be a number"));

        let invalid_username = parse_player_stats_component_id("player-stats-page:1:not-a-name!")
            .unwrap()
            .unwrap_err();
        assert!(invalid_username.to_string().contains("invalid player stats button payload"));
    }
}
