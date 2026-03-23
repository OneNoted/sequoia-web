use std::collections::{HashMap, HashSet};
use std::env;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use reqwest::StatusCode;
use sequoia_home_shared::{
    CreateGuideRequest, DiscordRuntimeConfig, DiscordRuntimeConfigSource,
    GetDiscordRuntimeConfigResponse, GuideActor, GuideArticleDetail, GuideArticleSummary,
    GuideRevision, InternalCreateGuideRequest, InternalUpdateGuideRequest,
    ReplaceDiscordRuntimeConfigRequest, SiteHealthResponse, SiteStatusResponse, UpdateGuideRequest,
};
use serde::de::DeserializeOwned;
use serenity::all::{
    ChannelId, Command, CommandDataOptionValue, CommandInteraction, CommandOptionType,
    CreateActionRow, CreateCommand, CreateCommandOption, CreateEmbed, CreateInputText,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage, CreateModal,
    GatewayIntents, GuildId, InputTextStyle, Interaction, Member, ModalInteraction, Permissions,
    Ready, RoleId, UserId,
};
use serenity::async_trait;
use serenity::prelude::{Client, Context as DiscordContext, EventHandler, Mutex, TypeMapKey};

const WRITE_COOLDOWN_SECS: u64 = 10;
const CMD_GUIDE_CREATE: &str = "guide create";
const CMD_GUIDE_UPDATE: &str = "guide update";

#[derive(Clone)]
struct BotConfig {
    token: String,
    guild_id: Option<GuildId>,
    api_base_url: String,
    internal_bot_token: String,
}

impl BotConfig {
    fn from_env() -> Result<Self> {
        let token = env::var("DISCORD_BOT_TOKEN").context("DISCORD_BOT_TOKEN is required")?;
        let guild_id = parse_opt_id(&env::var("DISCORD_GUILD_ID").unwrap_or_default())?;
        let api_base_url = env::var("API_BASE_URL").context("API_BASE_URL is required")?;
        let internal_bot_token =
            env::var("INTERNAL_BOT_TOKEN").context("INTERNAL_BOT_TOKEN is required")?;

        Ok(Self {
            token,
            guild_id,
            api_base_url: api_base_url.trim_end_matches('/').to_string(),
            internal_bot_token,
        })
    }
}

fn parse_id_set<T>(ids: &[String]) -> Result<HashSet<T>>
where
    T: From<u64> + Eq + std::hash::Hash,
{
    ids.iter()
        .map(|id| {
            let parsed: u64 = id
                .trim()
                .parse()
                .with_context(|| format!("Invalid numeric ID: {}", id.trim()))?;
            Ok(T::from(parsed))
        })
        .collect()
}

fn parse_opt_id<T>(raw: &str) -> Result<Option<T>>
where
    T: From<u64>,
{
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    let parsed = trimmed
        .parse::<u64>()
        .with_context(|| format!("Invalid numeric ID: {trimmed}"))?;
    Ok(Some(T::from(parsed)))
}

struct BotState {
    config: BotConfig,
    http: reqwest::Client,
    cooldowns: Mutex<HashMap<UserId, Instant>>,
}

impl BotState {
    fn new(config: BotConfig) -> Self {
        Self {
            config,
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(20))
                .build()
                .expect("HTTP client"),
            cooldowns: Mutex::new(HashMap::new()),
        }
    }

    async fn enforce_write_cooldown(&self, user_id: UserId) -> Result<()> {
        let mut map = self.cooldowns.lock().await;
        let now = Instant::now();
        let cooldown = Duration::from_secs(WRITE_COOLDOWN_SECS);

        if let Some(last_used) = map.get(&user_id).copied() {
            let elapsed = now.duration_since(last_used);
            if elapsed < cooldown {
                let wait_secs = cooldown.saturating_sub(elapsed).as_secs();
                anyhow::bail!("Write cooldown active. Retry in {wait_secs}s.");
            }
        }

        map.insert(user_id, now);
        Ok(())
    }

    async fn can_write_in_context(
        &self,
        ctx: &DiscordContext,
        channel_id: ChannelId,
        member: Option<&Member>,
    ) -> Result<()> {
        let runtime_config = self.fetch_runtime_config().await?;
        if runtime_config.guides_channel_ids.is_empty() {
            anyhow::bail!("GUIDES_CHANNEL_IDS is empty; write commands are disabled.");
        }

        if !self
            .is_allowlisted_guides_channel(ctx, channel_id, &runtime_config)
            .await?
        {
            anyhow::bail!("This channel is not allowlisted for guide write commands.");
        }

        let member = member.context("Write commands must be used inside a guild channel.")?;
        if runtime_config.editor_role_ids.is_empty() {
            anyhow::bail!("EDITOR_ROLE_IDS is empty; write commands are disabled.");
        }

        let has_editor_role = member
            .roles
            .iter()
            .any(|role_id| runtime_config.editor_role_ids.contains(role_id));
        if !has_editor_role {
            anyhow::bail!("You do not have an editor role required for this command.");
        }

        Ok(())
    }

    async fn is_allowlisted_guides_channel(
        &self,
        ctx: &DiscordContext,
        channel_id: ChannelId,
        runtime_config: &RuntimeConfigIds,
    ) -> Result<bool> {
        if runtime_config.guides_channel_ids.contains(&channel_id) {
            return Ok(true);
        }

        let channel = channel_id
            .to_channel(&ctx.http)
            .await
            .context("Failed to resolve Discord channel for allowlist check")?;

        if let serenity::all::Channel::Guild(guild_channel) = channel
            && let Some(parent_id) = guild_channel.parent_id
        {
            return Ok(runtime_config.guides_channel_ids.contains(&parent_id));
        }

        Ok(false)
    }

    async fn fetch_runtime_config_response(&self) -> Result<GetDiscordRuntimeConfigResponse> {
        api_get(self, "/api/internal/discord-config")
            .await
            .map_err(|e| anyhow::anyhow!("failed to load runtime config: {e}"))
    }

    async fn fetch_runtime_config(&self) -> Result<RuntimeConfigIds> {
        let response = self.fetch_runtime_config_response().await?;
        RuntimeConfigIds::from_config(&response.config)
    }

    fn actor_from_command(&self, interaction: &CommandInteraction) -> Result<GuideActor> {
        let member = interaction
            .member
            .as_ref()
            .context("Config commands require guild membership context.")?;

        let roles = member.roles.iter().map(|r| r.to_string()).collect();
        Ok(GuideActor {
            discord_id: interaction.user.id.to_string(),
            username: interaction.user.name.clone(),
            avatar_url: interaction.user.avatar_url(),
            roles,
        })
    }

    fn actor_from_interaction(&self, interaction: &ModalInteraction) -> Result<GuideActor> {
        let member = interaction
            .member
            .as_ref()
            .context("Write commands require guild membership context.")?;

        let roles = member.roles.iter().map(|r| r.to_string()).collect();
        Ok(GuideActor {
            discord_id: interaction.user.id.to_string(),
            username: interaction.user.name.clone(),
            avatar_url: interaction.user.avatar_url(),
            roles,
        })
    }
}

struct RuntimeConfigIds {
    editor_role_ids: HashSet<RoleId>,
    guides_channel_ids: HashSet<ChannelId>,
    audit_channel_id: Option<ChannelId>,
}

impl RuntimeConfigIds {
    fn from_config(config: &DiscordRuntimeConfig) -> Result<Self> {
        Ok(Self {
            editor_role_ids: parse_id_set::<RoleId>(&config.editor_role_ids)?,
            guides_channel_ids: parse_id_set::<ChannelId>(&config.guides_channel_ids)?,
            audit_channel_id: parse_opt_id(config.audit_channel_id.as_deref().unwrap_or_default())?,
        })
    }
}

struct SharedState;
impl TypeMapKey for SharedState {
    type Value = Arc<BotState>;
}

struct Handler;

#[async_trait]
impl EventHandler for Handler {
    async fn ready(&self, ctx: DiscordContext, ready: Ready) {
        tracing::info!("Connected as {}", ready.user.tag());

        let state = {
            let data = ctx.data.read().await;
            data.get::<SharedState>().cloned()
        };

        let Some(state) = state else {
            tracing::error!("Missing shared state");
            return;
        };

        let commands = vec![guide_command(), site_command(), config_command()];

        let result = if let Some(guild_id) = state.config.guild_id {
            guild_id.set_commands(&ctx.http, commands).await.map(|_| ())
        } else {
            Command::set_global_commands(&ctx.http, commands)
                .await
                .map(|_| ())
        };

        if let Err(e) = result {
            tracing::error!("Failed to register slash commands: {e}");
        }
    }

    async fn interaction_create(&self, ctx: DiscordContext, interaction: Interaction) {
        match interaction {
            Interaction::Command(command) => {
                if let Err(e) = handle_command(&ctx, &command).await {
                    tracing::error!("Command handling failed: {e}");
                    let _ = reply_ephemeral(&ctx, &command, &format!("Error: {e}")).await;
                }
            }
            Interaction::Modal(modal) => {
                if let Err(e) = handle_modal(&ctx, &modal).await {
                    tracing::error!("Modal handling failed: {e}");
                    let _ = reply_modal_ephemeral(&ctx, &modal, &format!("Error: {e}")).await;
                }
            }
            _ => {}
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "sequoia_discord_bot=info,serenity=info".into()),
        )
        .init();

    let config = BotConfig::from_env()?;
    let state = Arc::new(BotState::new(config.clone()));

    let intents = GatewayIntents::GUILD_MESSAGES
        | GatewayIntents::DIRECT_MESSAGES
        | GatewayIntents::GUILDS
        | GatewayIntents::MESSAGE_CONTENT;

    let mut client = Client::builder(config.token, intents)
        .event_handler(Handler)
        .await
        .context("Failed to create Discord client")?;

    {
        let mut data = client.data.write().await;
        data.insert::<SharedState>(state);
    }

    client.start().await.context("Discord client failed")
}

fn guide_command() -> CreateCommand {
    let get = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "get",
        "Get one guide by slug",
    )
    .add_sub_option(
        CreateCommandOption::new(CommandOptionType::String, "slug", "Guide slug").required(true),
    );

    let list = CreateCommandOption::new(CommandOptionType::SubCommand, "list", "List guides")
        .add_sub_option(
            CreateCommandOption::new(
                CommandOptionType::String,
                "category",
                "Optional category filter",
            )
            .required(false),
        );

    let create = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "create",
        "Create a new guide",
    );

    let update = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "update",
        "Update an existing guide",
    )
    .add_sub_option(
        CreateCommandOption::new(CommandOptionType::String, "slug", "Guide slug").required(true),
    );

    let revisions = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "revisions",
        "Show recent guide revisions",
    )
    .add_sub_option(
        CreateCommandOption::new(CommandOptionType::String, "slug", "Guide slug").required(true),
    );

    CreateCommand::new("guide")
        .description("Guides utility commands")
        .add_option(get)
        .add_option(list)
        .add_option(create)
        .add_option(update)
        .add_option(revisions)
}

fn site_command() -> CreateCommand {
    let health = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "health",
        "Website/API health",
    );
    let status = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "status",
        "Website/API status",
    );

    CreateCommand::new("site")
        .description("Site operations commands")
        .add_option(health)
        .add_option(status)
}

fn config_command() -> CreateCommand {
    let show = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "show",
        "Show the current runtime config",
    );

    let editor_role = CreateCommandOption::new(
        CommandOptionType::SubCommandGroup,
        "editor-role",
        "Manage editor roles",
    )
    .add_sub_option(
        CreateCommandOption::new(CommandOptionType::SubCommand, "add", "Add an editor role")
            .add_sub_option(
                CreateCommandOption::new(CommandOptionType::Role, "role", "Role to add")
                    .required(true),
            ),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::SubCommand,
            "remove",
            "Remove an editor role",
        )
        .add_sub_option(
            CreateCommandOption::new(CommandOptionType::Role, "role", "Role to remove")
                .required(true),
        ),
    );

    let guide_channel = CreateCommandOption::new(
        CommandOptionType::SubCommandGroup,
        "guide-channel",
        "Manage allowlisted guide channels",
    )
    .add_sub_option(
        CreateCommandOption::new(CommandOptionType::SubCommand, "add", "Add a guide channel")
            .add_sub_option(
                CreateCommandOption::new(CommandOptionType::Channel, "channel", "Channel to add")
                    .required(true),
            ),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::SubCommand,
            "remove",
            "Remove a guide channel",
        )
        .add_sub_option(
            CreateCommandOption::new(CommandOptionType::Channel, "channel", "Channel to remove")
                .required(true),
        ),
    );

    let audit_channel = CreateCommandOption::new(
        CommandOptionType::SubCommandGroup,
        "audit-channel",
        "Manage the audit channel",
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::SubCommand,
            "set",
            "Set the audit channel",
        )
        .add_sub_option(
            CreateCommandOption::new(CommandOptionType::Channel, "channel", "Audit channel")
                .required(true),
        ),
    )
    .add_sub_option(CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "clear",
        "Clear the audit channel",
    ));

    CreateCommand::new("config")
        .description("Manage Discord runtime config")
        .default_member_permissions(Permissions::MANAGE_GUILD)
        .add_option(show)
        .add_option(editor_role)
        .add_option(guide_channel)
        .add_option(audit_channel)
}

async fn handle_command(ctx: &DiscordContext, command: &CommandInteraction) -> Result<()> {
    let state = read_state(ctx).await?;

    match command.data.name.as_str() {
        "guide" => handle_guide_command(ctx, command, &state).await,
        "site" => handle_site_command(ctx, command, &state).await,
        "config" => handle_config_command(ctx, command, &state).await,
        _ => reply_ephemeral(ctx, command, "Unknown command.")
            .await
            .map_err(Into::into),
    }
}

async fn handle_modal(ctx: &DiscordContext, modal: &ModalInteraction) -> Result<()> {
    let state = read_state(ctx).await?;

    if modal.data.custom_id == "guide_create_modal" {
        handle_guide_create_modal(ctx, modal, &state).await
    } else if let Some(slug) = modal.data.custom_id.strip_prefix("guide_update_modal:") {
        handle_guide_update_modal(ctx, modal, &state, slug).await
    } else {
        reply_modal_ephemeral(ctx, modal, "Unknown modal interaction.").await?;
        Ok(())
    }
}

async fn handle_guide_command(
    ctx: &DiscordContext,
    command: &CommandInteraction,
    state: &Arc<BotState>,
) -> Result<()> {
    let Some(subcommand) = command.data.options.first() else {
        reply_ephemeral(ctx, command, "Missing subcommand.").await?;
        return Ok(());
    };

    match subcommand.name.as_str() {
        "get" => {
            let slug = required_str_option(subcommand, "slug")?;
            let endpoint = format!("/api/internal/guides/articles/{slug}");
            match api_get::<GuideArticleDetail>(state, &endpoint).await {
                Ok(guide) => {
                    let body = format!(
                        "**{}**\nCategory: `{}`\nAuthor: {}\nPath: `/guides/{}`",
                        guide.title, guide.category, guide.author_name, guide.slug
                    );
                    reply_ephemeral(ctx, command, &body).await?;
                }
                Err(ApiError::Status(StatusCode::NOT_FOUND)) => {
                    reply_ephemeral(ctx, command, "Guide not found.").await?;
                }
                Err(e) => return Err(anyhow::anyhow!("failed to fetch guide: {e}")),
            }
        }
        "list" => {
            let category = optional_str_option(subcommand, "category");
            let endpoint = if let Some(cat) = category {
                format!("/api/internal/guides/articles?category={cat}")
            } else {
                "/api/internal/guides/articles".to_string()
            };

            let guides = api_get::<Vec<GuideArticleSummary>>(state, &endpoint).await?;
            if guides.is_empty() {
                reply_ephemeral(ctx, command, "No guides found.").await?;
                return Ok(());
            }

            let lines = guides
                .iter()
                .take(15)
                .map(|g| format!("• `{}` — {} ({})", g.slug, g.title, g.category))
                .collect::<Vec<_>>()
                .join("\n");
            reply_ephemeral(ctx, command, &lines).await?;
        }
        "create" => {
            state
                .can_write_in_context(
                    ctx,
                    command.channel_id,
                    command.member.as_ref().map(|m| m.as_ref()),
                )
                .await?;

            let modal = CreateModal::new("guide_create_modal", "Create Guide").components(vec![
                CreateActionRow::InputText(
                    CreateInputText::new(InputTextStyle::Short, "Title", "title")
                        .required(true)
                        .max_length(120),
                ),
                CreateActionRow::InputText(
                    CreateInputText::new(InputTextStyle::Short, "Category", "category")
                        .required(true)
                        .max_length(64),
                ),
                CreateActionRow::InputText(
                    CreateInputText::new(
                        InputTextStyle::Paragraph,
                        "Content (Markdown)",
                        "content",
                    )
                    .required(true)
                    .max_length(4000),
                ),
            ]);

            command
                .create_response(&ctx.http, CreateInteractionResponse::Modal(modal))
                .await?;
        }
        "update" => {
            state
                .can_write_in_context(
                    ctx,
                    command.channel_id,
                    command.member.as_ref().map(|m| m.as_ref()),
                )
                .await?;

            let slug = required_str_option(subcommand, "slug")?;
            let custom_id = format!("guide_update_modal:{slug}");
            let modal = CreateModal::new(custom_id, "Update Guide").components(vec![
                CreateActionRow::InputText(
                    CreateInputText::new(InputTextStyle::Short, "Title (optional)", "title")
                        .required(false)
                        .max_length(120),
                ),
                CreateActionRow::InputText(
                    CreateInputText::new(InputTextStyle::Short, "Category (optional)", "category")
                        .required(false)
                        .max_length(64),
                ),
                CreateActionRow::InputText(
                    CreateInputText::new(
                        InputTextStyle::Paragraph,
                        "Content (optional Markdown)",
                        "content",
                    )
                    .required(false)
                    .max_length(4000),
                ),
            ]);

            command
                .create_response(&ctx.http, CreateInteractionResponse::Modal(modal))
                .await?;
        }
        "revisions" => {
            let slug = required_str_option(subcommand, "slug")?;
            let endpoint = format!("/api/internal/guides/articles/{slug}/revisions");
            let revisions = api_get::<Vec<GuideRevision>>(state, &endpoint).await?;
            if revisions.is_empty() {
                reply_ephemeral(ctx, command, "No revisions found.").await?;
                return Ok(());
            }

            let lines = revisions
                .iter()
                .take(10)
                .map(|r| format!("• #{} by {} at {}", r.id, r.editor_name, r.created_at))
                .collect::<Vec<_>>()
                .join("\n");
            reply_ephemeral(ctx, command, &lines).await?;
        }
        _ => reply_ephemeral(ctx, command, "Unknown guide subcommand.").await?,
    }

    Ok(())
}

async fn handle_site_command(
    ctx: &DiscordContext,
    command: &CommandInteraction,
    state: &Arc<BotState>,
) -> Result<()> {
    let Some(subcommand) = command.data.options.first() else {
        reply_ephemeral(ctx, command, "Missing subcommand.").await?;
        return Ok(());
    };

    match subcommand.name.as_str() {
        "health" => match api_get::<SiteHealthResponse>(state, "/api/internal/site/health").await {
            Ok(health) => {
                reply_ephemeral(ctx, command, &format!("Site health: `{}`", health.status)).await?;
            }
            Err(ApiError::Status(code)) => {
                reply_ephemeral(
                    ctx,
                    command,
                    &format!("Site health endpoint returned `{code}`"),
                )
                .await?;
            }
            Err(e) => return Err(anyhow::anyhow!("site health failed: {e}")),
        },
        "status" => match api_get::<SiteStatusResponse>(state, "/api/internal/site/status").await {
            Ok(status) => {
                let msg = format!(
                    "Status: `{}`\nEnvironment: `{}`\nGuides: `{}`\nUsers: `{}`\nDB OK: `{}`",
                    status.status,
                    status.environment,
                    status.guides_count,
                    status.users_count,
                    status.db_ok
                );
                reply_ephemeral(ctx, command, &msg).await?;
            }
            Err(ApiError::Status(code)) => {
                reply_ephemeral(
                    ctx,
                    command,
                    &format!("Site status endpoint returned `{code}`"),
                )
                .await?;
            }
            Err(e) => return Err(anyhow::anyhow!("site status failed: {e}")),
        },
        _ => reply_ephemeral(ctx, command, "Unknown site subcommand.").await?,
    }

    Ok(())
}

async fn handle_config_command(
    ctx: &DiscordContext,
    command: &CommandInteraction,
    state: &Arc<BotState>,
) -> Result<()> {
    ensure_manage_guild(command)?;

    let Some(option) = command.data.options.first() else {
        reply_ephemeral(ctx, command, "Missing subcommand.").await?;
        return Ok(());
    };

    let actor = state.actor_from_command(command)?;

    match option.name.as_str() {
        "show" => {
            let config = state.fetch_runtime_config_response().await?;
            reply_ephemeral(ctx, command, &format_runtime_config(&config)).await?;
        }
        "editor-role" => {
            let nested = first_group_subcommand(option)?;
            let role_id = required_role_option(nested, "role")?;
            let mut config = state.fetch_runtime_config_response().await?;
            let action = match nested.name.as_str() {
                "add" => {
                    insert_sorted_unique(&mut config.config.editor_role_ids, role_id.to_string());
                    "editor-role add"
                }
                "remove" => {
                    remove_string_id(&mut config.config.editor_role_ids, &role_id.to_string());
                    "editor-role remove"
                }
                _ => anyhow::bail!("Unknown editor-role subcommand."),
            };
            let updated = replace_runtime_config(state, &config.config).await?;
            reply_ephemeral(ctx, command, &format_runtime_config(&updated)).await?;
            send_config_audit_embed(ctx, &updated.config, &actor, action).await;
        }
        "guide-channel" => {
            let nested = first_group_subcommand(option)?;
            let channel_id = required_channel_option(nested, "channel")?;
            let mut config = state.fetch_runtime_config_response().await?;
            let action = match nested.name.as_str() {
                "add" => {
                    insert_sorted_unique(
                        &mut config.config.guides_channel_ids,
                        channel_id.to_string(),
                    );
                    "guide-channel add"
                }
                "remove" => {
                    remove_string_id(
                        &mut config.config.guides_channel_ids,
                        &channel_id.to_string(),
                    );
                    "guide-channel remove"
                }
                _ => anyhow::bail!("Unknown guide-channel subcommand."),
            };
            let updated = replace_runtime_config(state, &config.config).await?;
            reply_ephemeral(ctx, command, &format_runtime_config(&updated)).await?;
            send_config_audit_embed(ctx, &updated.config, &actor, action).await;
        }
        "audit-channel" => {
            let nested = first_group_subcommand(option)?;
            let mut config = state.fetch_runtime_config_response().await?;
            let action = match nested.name.as_str() {
                "set" => {
                    let channel_id = required_channel_option(nested, "channel")?;
                    config.config.audit_channel_id = Some(channel_id.to_string());
                    "audit-channel set"
                }
                "clear" => {
                    config.config.audit_channel_id = None;
                    "audit-channel clear"
                }
                _ => anyhow::bail!("Unknown audit-channel subcommand."),
            };
            let updated = replace_runtime_config(state, &config.config).await?;
            reply_ephemeral(ctx, command, &format_runtime_config(&updated)).await?;
            send_config_audit_embed(ctx, &updated.config, &actor, action).await;
        }
        _ => {
            reply_ephemeral(ctx, command, "Unknown config subcommand.").await?;
        }
    }

    Ok(())
}

async fn handle_guide_create_modal(
    ctx: &DiscordContext,
    modal: &ModalInteraction,
    state: &Arc<BotState>,
) -> Result<()> {
    state
        .can_write_in_context(ctx, modal.channel_id, modal.member.as_ref())
        .await?;
    state.enforce_write_cooldown(modal.user.id).await?;

    let title = modal_value(modal, "title").context("Missing title input")?;
    let category = modal_value(modal, "category").context("Missing category input")?;
    let content = modal_value(modal, "content").context("Missing content input")?;
    let actor = state.actor_from_interaction(modal)?;

    let req = InternalCreateGuideRequest {
        actor: actor.clone(),
        command: CMD_GUIDE_CREATE.to_string(),
        article: CreateGuideRequest {
            title,
            content,
            category,
        },
    };

    match api_post::<InternalCreateGuideRequest, GuideArticleDetail>(
        state,
        "/api/internal/guides/articles",
        &req,
    )
    .await
    {
        Ok(guide) => {
            let content = format!(
                "Guide created: **{}** (`{}`)\nPath: `/guides/{}`",
                guide.title, guide.slug, guide.slug
            );
            reply_modal_ephemeral(ctx, modal, &content).await?;
            send_audit_embed(
                ctx,
                state,
                &actor,
                "create",
                Some(&guide.slug),
                "success",
                None,
            )
            .await;
        }
        Err(e) => {
            let err_msg = format!("Failed to create guide: {e}");
            reply_modal_ephemeral(ctx, modal, &err_msg).await?;
            send_audit_embed(ctx, state, &actor, "create", None, "error", Some(&err_msg)).await;
        }
    }

    Ok(())
}

async fn handle_guide_update_modal(
    ctx: &DiscordContext,
    modal: &ModalInteraction,
    state: &Arc<BotState>,
    slug: &str,
) -> Result<()> {
    state
        .can_write_in_context(ctx, modal.channel_id, modal.member.as_ref())
        .await?;
    state.enforce_write_cooldown(modal.user.id).await?;

    let title = modal_value(modal, "title").filter(|v| !v.is_empty());
    let category = modal_value(modal, "category").filter(|v| !v.is_empty());
    let content = modal_value(modal, "content").filter(|v| !v.is_empty());

    if title.is_none() && category.is_none() && content.is_none() {
        reply_modal_ephemeral(ctx, modal, "No update fields were provided.").await?;
        return Ok(());
    }

    let actor = state.actor_from_interaction(modal)?;
    let req = InternalUpdateGuideRequest {
        actor: actor.clone(),
        command: CMD_GUIDE_UPDATE.to_string(),
        article: UpdateGuideRequest {
            title,
            content,
            category,
        },
    };
    let endpoint = format!("/api/internal/guides/articles/{slug}");

    match api_put::<InternalUpdateGuideRequest, GuideArticleDetail>(state, &endpoint, &req).await {
        Ok(guide) => {
            let content = format!(
                "Guide updated: **{}** (`{}`)\nPath: `/guides/{}`",
                guide.title, guide.slug, guide.slug
            );
            reply_modal_ephemeral(ctx, modal, &content).await?;
            send_audit_embed(
                ctx,
                state,
                &actor,
                "update",
                Some(&guide.slug),
                "success",
                None,
            )
            .await;
        }
        Err(e) => {
            let err_msg = format!("Failed to update guide: {e}");
            reply_modal_ephemeral(ctx, modal, &err_msg).await?;
            send_audit_embed(
                ctx,
                state,
                &actor,
                "update",
                Some(slug),
                "error",
                Some(&err_msg),
            )
            .await;
        }
    }

    Ok(())
}

async fn send_audit_embed(
    ctx: &DiscordContext,
    state: &Arc<BotState>,
    actor: &GuideActor,
    action: &str,
    slug: Option<&str>,
    result: &str,
    error: Option<&str>,
) {
    let Ok(runtime_config) = state.fetch_runtime_config().await else {
        return;
    };

    let Some(channel_id) = runtime_config.audit_channel_id else {
        return;
    };

    let mut embed = CreateEmbed::new()
        .title("Guide Write Audit")
        .field(
            "Actor",
            format!("{} ({})", actor.username, actor.discord_id),
            false,
        )
        .field("Action", action, true)
        .field("Result", result, true)
        .field("Time", chrono::Utc::now().to_rfc3339(), false);

    if let Some(slug) = slug {
        embed = embed.field("Slug", slug, true);
    }
    if let Some(error) = error {
        embed = embed.field("Error", error, false);
    }

    let message = CreateMessage::new().embed(embed);
    if let Err(e) = channel_id.send_message(&ctx.http, message).await {
        tracing::warn!("Failed to send audit message: {e}");
    }
}

async fn send_config_audit_embed(
    ctx: &DiscordContext,
    config: &DiscordRuntimeConfig,
    actor: &GuideActor,
    action: &str,
) {
    let audit_channel_id = match config.audit_channel_id.as_deref() {
        Some(raw) => parse_opt_id::<ChannelId>(raw).ok().flatten(),
        None => None,
    };

    let Some(channel_id) = audit_channel_id else {
        return;
    };

    let embed = CreateEmbed::new()
        .title("Discord Config Audit")
        .field(
            "Actor",
            format!("{} ({})", actor.username, actor.discord_id),
            false,
        )
        .field("Action", action, true)
        .field("Time", chrono::Utc::now().to_rfc3339(), false)
        .field("Config", format_runtime_config_body(config), false);

    let message = CreateMessage::new().embed(embed);
    if let Err(e) = channel_id.send_message(&ctx.http, message).await {
        tracing::warn!("Failed to send config audit message: {e}");
    }
}

async fn read_state(ctx: &DiscordContext) -> Result<Arc<BotState>> {
    let data = ctx.data.read().await;
    data.get::<SharedState>()
        .cloned()
        .context("Shared state not initialized")
}

fn required_str_option(option: &serenity::all::CommandDataOption, name: &str) -> Result<String> {
    let sub_options = subcommand_options(option).context("Expected subcommand options")?;
    let value = sub_options
        .iter()
        .find(|o| o.name == name)
        .and_then(|o| match &o.value {
            CommandDataOptionValue::String(v) => Some(v.clone()),
            _ => None,
        })
        .context(format!("Missing required option: {name}"))?;
    Ok(value)
}

fn required_role_option(option: &serenity::all::CommandDataOption, name: &str) -> Result<RoleId> {
    let sub_options = subcommand_options(option).context("Expected subcommand options")?;
    let value = sub_options
        .iter()
        .find(|o| o.name == name)
        .and_then(|o| match &o.value {
            CommandDataOptionValue::Role(v) => Some(*v),
            _ => None,
        })
        .context(format!("Missing required role option: {name}"))?;
    Ok(value)
}

fn required_channel_option(
    option: &serenity::all::CommandDataOption,
    name: &str,
) -> Result<ChannelId> {
    let sub_options = subcommand_options(option).context("Expected subcommand options")?;
    let value = sub_options
        .iter()
        .find(|o| o.name == name)
        .and_then(|o| match &o.value {
            CommandDataOptionValue::Channel(v) => Some(*v),
            _ => None,
        })
        .context(format!("Missing required channel option: {name}"))?;
    Ok(value)
}

fn optional_str_option(option: &serenity::all::CommandDataOption, name: &str) -> Option<String> {
    let sub_options = subcommand_options(option)?;
    sub_options
        .iter()
        .find(|o| o.name == name)
        .and_then(|o| match &o.value {
            CommandDataOptionValue::String(v) => Some(v.clone()),
            _ => None,
        })
}

fn subcommand_options(
    option: &serenity::all::CommandDataOption,
) -> Option<&Vec<serenity::all::CommandDataOption>> {
    match &option.value {
        CommandDataOptionValue::SubCommand(options) => Some(options),
        _ => None,
    }
}

fn subcommand_group_options(
    option: &serenity::all::CommandDataOption,
) -> Option<&Vec<serenity::all::CommandDataOption>> {
    match &option.value {
        CommandDataOptionValue::SubCommandGroup(options) => Some(options),
        _ => None,
    }
}

fn first_group_subcommand(
    option: &serenity::all::CommandDataOption,
) -> Result<&serenity::all::CommandDataOption> {
    subcommand_group_options(option)
        .and_then(|options| options.first())
        .context("Expected subcommand group options")
}

fn modal_value(modal: &ModalInteraction, custom_id: &str) -> Option<String> {
    for row in &modal.data.components {
        for component in &row.components {
            if let serenity::all::ActionRowComponent::InputText(input) = component
                && input.custom_id == custom_id
            {
                return input.value.clone();
            }
        }
    }
    None
}

async fn reply_ephemeral(
    ctx: &DiscordContext,
    command: &CommandInteraction,
    content: &str,
) -> serenity::Result<()> {
    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(content)
                    .ephemeral(true),
            ),
        )
        .await
}

async fn reply_modal_ephemeral(
    ctx: &DiscordContext,
    modal: &ModalInteraction,
    content: &str,
) -> serenity::Result<()> {
    modal
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(content)
                    .ephemeral(true),
            ),
        )
        .await
}

#[derive(Debug)]
enum ApiError {
    Status(StatusCode),
    Transport(anyhow::Error),
    Decode(anyhow::Error),
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Status(s) => write!(f, "HTTP {s}"),
            Self::Transport(e) => write!(f, "{e}"),
            Self::Decode(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ApiError {}

async fn api_get<T: DeserializeOwned>(
    state: &BotState,
    path: &str,
) -> std::result::Result<T, ApiError> {
    let url = format!("{}{}", state.config.api_base_url, path);
    let response = state
        .http
        .get(url)
        .bearer_auth(&state.config.internal_bot_token)
        .send()
        .await
        .map_err(|e| ApiError::Transport(anyhow::anyhow!(e)))?;
    decode_response(response).await
}

async fn api_post<B: serde::Serialize, T: DeserializeOwned>(
    state: &BotState,
    path: &str,
    body: &B,
) -> std::result::Result<T, ApiError> {
    let url = format!("{}{}", state.config.api_base_url, path);
    let response = state
        .http
        .post(url)
        .bearer_auth(&state.config.internal_bot_token)
        .json(body)
        .send()
        .await
        .map_err(|e| ApiError::Transport(anyhow::anyhow!(e)))?;
    decode_response(response).await
}

async fn api_put<B: serde::Serialize, T: DeserializeOwned>(
    state: &BotState,
    path: &str,
    body: &B,
) -> std::result::Result<T, ApiError> {
    let url = format!("{}{}", state.config.api_base_url, path);
    let response = state
        .http
        .put(url)
        .bearer_auth(&state.config.internal_bot_token)
        .json(body)
        .send()
        .await
        .map_err(|e| ApiError::Transport(anyhow::anyhow!(e)))?;
    decode_response(response).await
}

async fn decode_response<T: DeserializeOwned>(
    response: reqwest::Response,
) -> std::result::Result<T, ApiError> {
    let status = response.status();
    if !status.is_success() {
        return Err(ApiError::Status(status));
    }
    response
        .json::<T>()
        .await
        .map_err(|e| ApiError::Decode(anyhow::anyhow!(e)))
}

fn replace_runtime_config_request(
    config: &DiscordRuntimeConfig,
) -> ReplaceDiscordRuntimeConfigRequest {
    ReplaceDiscordRuntimeConfigRequest {
        editor_role_ids: config.editor_role_ids.clone(),
        guides_channel_ids: config.guides_channel_ids.clone(),
        audit_channel_id: config.audit_channel_id.clone(),
    }
}

async fn replace_runtime_config(
    state: &BotState,
    config: &DiscordRuntimeConfig,
) -> Result<GetDiscordRuntimeConfigResponse> {
    api_put(
        state,
        "/api/internal/discord-config",
        &replace_runtime_config_request(config),
    )
    .await
    .map_err(|e| anyhow::anyhow!("failed to update runtime config: {e}"))
}

fn ensure_manage_guild(command: &CommandInteraction) -> Result<()> {
    let member = command
        .member
        .as_ref()
        .context("Config commands must be used in a guild.")?;
    let permissions = member
        .permissions
        .context("Discord did not include member permissions for this command.")?;

    if !permissions.contains(Permissions::MANAGE_GUILD) {
        anyhow::bail!("You need Manage Server permission to use config commands.");
    }

    Ok(())
}

fn format_runtime_config(response: &GetDiscordRuntimeConfigResponse) -> String {
    let source = match response.source {
        DiscordRuntimeConfigSource::Database => "database",
        DiscordRuntimeConfigSource::Environment => "environment fallback",
    };

    format!(
        "Source: `{source}`\n{}",
        format_runtime_config_body(&response.config)
    )
}

fn format_runtime_config_body(config: &DiscordRuntimeConfig) -> String {
    format!(
        "Guild: `{}`\nEditor Roles: {}\nGuide Channels: {}\nAudit Channel: {}",
        config.guild_id,
        format_role_mentions(&config.editor_role_ids),
        format_channel_mentions(&config.guides_channel_ids),
        config
            .audit_channel_id
            .as_deref()
            .map(format_channel_mention)
            .unwrap_or_else(|| "(none)".to_string()),
    )
}

fn format_role_mentions(ids: &[String]) -> String {
    format_mentions(ids, |id| format!("<@&{id}>"))
}

fn format_channel_mentions(ids: &[String]) -> String {
    format_mentions(ids, format_channel_mention)
}

fn format_channel_mention(id: &str) -> String {
    format!("<#{id}>")
}

fn format_mentions<F>(ids: &[String], formatter: F) -> String
where
    F: Fn(&str) -> String,
{
    if ids.is_empty() {
        "(none)".to_string()
    } else {
        ids.iter()
            .map(|id| formatter(id))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

fn insert_sorted_unique(items: &mut Vec<String>, value: String) {
    if !items.iter().any(|item| item == &value) {
        items.push(value);
        items.sort();
    }
}

fn remove_string_id(items: &mut Vec<String>, value: &str) {
    items.retain(|item| item != value);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_sorted_unique_deduplicates_and_orders() {
        let mut items = vec!["3".to_string(), "1".to_string()];
        insert_sorted_unique(&mut items, "2".to_string());
        insert_sorted_unique(&mut items, "2".to_string());
        assert_eq!(items, vec!["1", "2", "3"]);
    }

    #[test]
    fn remove_string_id_drops_matching_values() {
        let mut items = vec!["1".to_string(), "2".to_string(), "3".to_string()];
        remove_string_id(&mut items, "2");
        assert_eq!(items, vec!["1", "3"]);
    }

    #[test]
    fn format_runtime_config_mentions_channels_and_roles() {
        let response = GetDiscordRuntimeConfigResponse {
            config: DiscordRuntimeConfig {
                guild_id: "guild-1".to_string(),
                editor_role_ids: vec!["10".to_string()],
                guides_channel_ids: vec!["20".to_string(), "30".to_string()],
                audit_channel_id: Some("40".to_string()),
            },
            source: DiscordRuntimeConfigSource::Database,
        };

        let formatted = format_runtime_config(&response);
        assert!(formatted.contains("Source: `database`"));
        assert!(formatted.contains("<@&10>"));
        assert!(formatted.contains("<#20>"));
        assert!(formatted.contains("<#40>"));
    }
}
