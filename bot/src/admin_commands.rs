use anyhow::{Context, Result, bail};
use serenity::all::{
    ChannelId, CommandInteraction, CreateInteractionResponse, CreateInteractionResponseMessage,
    GuildId, ResolvedOption, ResolvedValue, RoleId,
};
use serenity::prelude::Context as DiscordContext;
use sqlx::PgPool;

use crate::config_store::{
    ProfileUpdate, RuleUpdate, TemplateField, add_rule, create_profile, get_profile_for_ops_guild,
    get_rule, load_managed_profiles, move_rule, remove_role, remove_rule, set_command_config,
    set_profile_enabled, set_rule_enabled, set_rule_template, update_profile, update_rule,
    upsert_role, validate_profile_locally,
};
use crate::managed_profile::{AccessPolicy, CommandKey, GuildScope, ManagedProfile, MessageVariant, RoleKind};
use crate::rule_engine::parse_duration_minutes;

pub struct AdminCommandResult {
    pub changed_config: bool,
}

struct AdminInvocation<'a> {
    group: &'a str,
    subcommand: &'a str,
    options: Vec<ResolvedOption<'a>>,
}

fn parse_admin_invocation(command: &CommandInteraction) -> Result<AdminInvocation<'_>> {
    let mut options = command.data.options();
    let Some(group_option) = options.pop() else {
        bail!("Missing admin subcommand group.");
    };

    match group_option.value {
        ResolvedValue::SubCommandGroup(mut subcommands) => {
            let Some(subcommand_option) = subcommands.pop() else {
                bail!("Missing admin subcommand.");
            };
            match subcommand_option.value {
                ResolvedValue::SubCommand(options) => Ok(AdminInvocation {
                    group: group_option.name,
                    subcommand: subcommand_option.name,
                    options,
                }),
                _ => bail!("Expected a subcommand under `{}`.", group_option.name),
            }
        }
        _ => bail!("Expected an admin subcommand group."),
    }
}

fn option_string<'a>(options: &'a [ResolvedOption<'a>], name: &str) -> Option<&'a str> {
    options.iter().find_map(|option| match (&option.name, &option.value) {
        (option_name, ResolvedValue::String(value)) if *option_name == name => Some(*value),
        _ => None,
    })
}

fn option_bool(options: &[ResolvedOption<'_>], name: &str) -> Option<bool> {
    options.iter().find_map(|option| match (&option.name, &option.value) {
        (option_name, ResolvedValue::Boolean(value)) if *option_name == name => Some(*value),
        _ => None,
    })
}

fn option_int(options: &[ResolvedOption<'_>], name: &str) -> Option<i64> {
    options.iter().find_map(|option| match (&option.name, &option.value) {
        (option_name, ResolvedValue::Integer(value)) if *option_name == name => Some(*value),
        _ => None,
    })
}

fn option_role(options: &[ResolvedOption<'_>], name: &str) -> Option<RoleId> {
    options.iter().find_map(|option| match (&option.name, &option.value) {
        (option_name, ResolvedValue::Role(role)) if *option_name == name => Some(role.id),
        _ => None,
    })
}

fn option_channel(options: &[ResolvedOption<'_>], name: &str) -> Option<ChannelId> {
    options.iter().find_map(|option| match (&option.name, &option.value) {
        (option_name, ResolvedValue::Channel(channel)) if *option_name == name => Some(channel.id),
        _ => None,
    })
}

fn parse_role_id_like(raw: &str) -> Result<RoleId> {
    let trimmed = raw.trim();
    let candidate = trimmed
        .strip_prefix("<@&")
        .and_then(|value| value.strip_suffix('>'))
        .unwrap_or(trimmed);
    let parsed = candidate
        .parse::<u64>()
        .with_context(|| format!("`{raw}` is not a valid Discord role ID"))?;
    Ok(RoleId::new(parsed))
}

fn resolve_role_binding_id(options: &[ResolvedOption<'_>], guild_scope: GuildScope) -> Result<RoleId> {
    let role_from_picker = option_role(options, "role");
    let role_from_id = option_string(options, "role_id")
        .map(parse_role_id_like)
        .transpose()?;

    if let (Some(from_picker), Some(from_id)) = (role_from_picker, role_from_id) {
        if from_picker != from_id {
            bail!(
                "When both `role` and `role_id` are provided, they must reference the same role."
            );
        }
        return Ok(from_picker);
    }

    match guild_scope {
        GuildScope::Source => role_from_id.or(role_from_picker).context(
            "Missing role_id. Source-guild role bindings must be provided as a numeric Discord role ID.",
        ),
        GuildScope::Ops => role_from_picker
            .or(role_from_id)
            .context("Missing role. Provide an ops role picker value or a numeric role_id."),
    }
}

async fn respond_ephemeral(
    ctx: &DiscordContext,
    command: &CommandInteraction,
    content: impl Into<String>,
) -> Result<()> {
    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(content.into())
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

fn parse_guild_scope(raw: &str) -> Result<GuildScope> {
    GuildScope::parse(raw).with_context(|| format!("Invalid guild_scope `{raw}`"))
}

fn parse_role_kind(raw: &str) -> Result<RoleKind> {
    RoleKind::parse(raw).with_context(|| format!("Invalid role_kind `{raw}`"))
}

fn parse_command_key(raw: &str) -> Result<CommandKey> {
    CommandKey::parse(raw).with_context(|| format!("Invalid command_key `{raw}`"))
}

fn parse_access_policy(raw: &str) -> Result<AccessPolicy> {
    AccessPolicy::parse(raw).with_context(|| format!("Invalid access_policy `{raw}`"))
}

fn parse_message_variant(raw: &str) -> Result<MessageVariant> {
    MessageVariant::parse(raw).with_context(|| format!("Invalid message_variant `{raw}`"))
}

fn parse_template_field(raw: &str) -> Result<TemplateField> {
    TemplateField::parse(raw).with_context(|| format!("Invalid template field `{raw}`"))
}

async fn validate_source_role(
    ctx: &DiscordContext,
    source_guild_id: GuildId,
    role_id: RoleId,
) -> Result<()> {
    let roles = source_guild_id.roles(&ctx.http).await?;
    if roles.contains_key(&role_id) {
        Ok(())
    } else {
        bail!("Role <@&{}> does not belong to the source guild.", role_id.get());
    }
}

async fn validate_ops_role(
    ctx: &DiscordContext,
    ops_guild_id: GuildId,
    role_id: RoleId,
) -> Result<()> {
    let roles = ops_guild_id.roles(&ctx.http).await?;
    if roles.contains_key(&role_id) {
        Ok(())
    } else {
        bail!("Role <@&{}> does not belong to this management guild.", role_id.get());
    }
}

async fn validate_ops_channel(
    ctx: &DiscordContext,
    ops_guild_id: GuildId,
    channel_id: ChannelId,
) -> Result<()> {
    let channel = channel_id.to_channel(&ctx.http).await?;
    match channel {
        serenity::all::Channel::Guild(guild_channel) if guild_channel.guild_id == ops_guild_id => Ok(()),
        _ => bail!("Channel <#{}> does not belong to this management guild.", channel_id.get()),
    }
}

async fn load_profile_for_command(
    db: &PgPool,
    command: &CommandInteraction,
) -> Result<ManagedProfile> {
    let Some(guild_id) = command.guild_id else {
        bail!("This command can only be used inside a server channel.");
    };
    get_profile_for_ops_guild(db, guild_id)
        .await?
        .context("No managed bot profile exists for this guild yet. Run `/bot-admin profile init` first.")
}

async fn validate_profile_against_discord(
    ctx: &DiscordContext,
    profile: &ManagedProfile,
) -> Result<Vec<String>> {
    let mut errors = validate_profile_locally(profile);

    for role_id in &profile.recruit_role_ids {
        if let Err(err) = validate_source_role(ctx, profile.source_guild_id, *role_id).await {
            errors.push(err.to_string());
        }
    }
    for role_id in &profile.promoted_role_ids {
        if let Err(err) = validate_source_role(ctx, profile.source_guild_id, *role_id).await {
            errors.push(err.to_string());
        }
    }
    if let Some(role_id) = profile.operator_role_id {
        if let Err(err) = validate_ops_role(ctx, profile.ops_guild_id, role_id).await {
            errors.push(err.to_string());
        }
    }
    if let Some(role_id) = profile.subscription_role_id {
        if let Err(err) = validate_ops_role(ctx, profile.ops_guild_id, role_id).await {
            errors.push(err.to_string());
        }
    }
    for rule in &profile.reminder_rules {
        if let Err(err) = validate_ops_channel(ctx, profile.ops_guild_id, rule.destination_channel_id).await {
            errors.push(err.to_string());
        }
        if let Some(role_id) = rule.ping_role_id {
            if let Err(err) = validate_ops_role(ctx, profile.ops_guild_id, role_id).await {
                errors.push(err.to_string());
            }
        }
    }

    Ok(errors)
}

fn format_profile_summary(profile: &ManagedProfile) -> String {
    let recruit_roles = if profile.recruit_role_ids.is_empty() {
        "none".to_string()
    } else {
        profile
            .recruit_role_ids
            .iter()
            .map(|role_id| format!("<@&{}>", role_id.get()))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let promoted_roles = if profile.promoted_role_ids.is_empty() {
        "none".to_string()
    } else {
        profile
            .promoted_role_ids
            .iter()
            .map(|role_id| format!("<@&{}>", role_id.get()))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let operator_role = profile
        .operator_role_id
        .map(|role_id| format!("<@&{}>", role_id.get()))
        .unwrap_or_else(|| "none".to_string());
    let subscription_role = profile
        .subscription_role_id
        .map(|role_id| format!("<@&{}>", role_id.get()))
        .unwrap_or_else(|| "none".to_string());
    let rules = if profile.reminder_rules.is_empty() {
        "none".to_string()
    } else {
        profile
            .reminder_rules
            .iter()
            .map(|rule| {
                format!(
                    "`{}` {} @ <#{}> ({}){}",
                    rule.rule_key,
                    rule.offset_minutes,
                    rule.destination_channel_id.get(),
                    rule.message_variant.as_str(),
                    if rule.create_review_thread {
                        " +thread"
                    } else {
                        ""
                    }
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let commands = profile
        .commands
        .values()
        .map(|command| {
            format!(
                "`{}` enabled={} access={} text_aliases={}",
                command.key.as_str(),
                command.enabled,
                command.access_policy.as_str(),
                command.allow_text_aliases
            )
        })
        .collect::<Vec<_>>()
        .join("\n");

    format!(
        "Profile `{}`\nEnabled: `{}`\nOps guild: `{}`\nSource guild: `{}`\nWynn guild: `{}`\nScan interval: `{}`s\nFull sync interval: `{}`s\nRecruit roles: {}\nPromoted roles: {}\nOperator role: {}\nSubscription role: {}\nRules:\n{}\nCommands:\n{}",
        profile.id,
        profile.enabled,
        profile.ops_guild_id.get(),
        profile.source_guild_id.get(),
        profile.wynn_guild_name,
        profile.scan_interval.as_secs(),
        profile.full_sync_interval.as_secs(),
        recruit_roles,
        promoted_roles,
        operator_role,
        subscription_role,
        rules,
        commands
    )
}

pub async fn handle_bot_admin_command(
    ctx: &DiscordContext,
    db: &PgPool,
    command: &CommandInteraction,
) -> Result<AdminCommandResult> {
    let Some(member) = command.member.as_ref() else {
        return respond_ephemeral(ctx, command, "This command can only be used inside a server channel.")
            .await
            .map(|_| AdminCommandResult {
                changed_config: false,
            });
    };
    let member_permissions = member.permissions.unwrap_or_default();
    if !member_permissions.manage_guild() {
        return respond_ephemeral(ctx, command, "You need `Manage Server` to use `/bot-admin`.")
            .await
            .map(|_| AdminCommandResult {
                changed_config: false,
            });
    }

    let invocation = parse_admin_invocation(command)?;
    let Some(current_guild_id) = command.guild_id else {
        bail!("This command can only be used inside a server channel.");
    };

    match (invocation.group, invocation.subcommand) {
        ("profile", "init") => {
            let source_guild_id_raw = option_string(&invocation.options, "source_guild_id")
                .context("Missing source_guild_id")?;
            let source_guild_id_value: u64 = source_guild_id_raw
                .parse()
                .context("source_guild_id must be a numeric Discord guild ID")?;
            let source_guild_id = GuildId::new(source_guild_id_value);
            let wynn_guild_name = option_string(&invocation.options, "wynn_guild_name");

            validate_ops_channel(ctx, current_guild_id, command.channel_id).await?;
            create_profile(db, current_guild_id, source_guild_id, wynn_guild_name).await?;
            respond_ephemeral(
                ctx,
                command,
                format!(
                    "Created a managed profile for ops guild `{}` -> source guild `{}`.",
                    current_guild_id.get(),
                    source_guild_id.get()
                ),
            )
            .await?;
            Ok(AdminCommandResult {
                changed_config: true,
            })
        }
        ("profile", "show") => {
            let profile = load_profile_for_command(db, command).await?;
            respond_ephemeral(ctx, command, format_profile_summary(&profile)).await?;
            Ok(AdminCommandResult {
                changed_config: false,
            })
        }
        ("profile", "enable") => {
            let profile = load_profile_for_command(db, command).await?;
            let errors = validate_profile_against_discord(ctx, &profile).await?;
            if !errors.is_empty() {
                respond_ephemeral(
                    ctx,
                    command,
                    format!("Profile validation failed:\n{}", errors.join("\n")),
                )
                .await?;
                return Ok(AdminCommandResult {
                    changed_config: false,
                });
            }
            set_profile_enabled(db, profile.id, true).await?;
            respond_ephemeral(ctx, command, "Profile enabled.").await?;
            Ok(AdminCommandResult {
                changed_config: true,
            })
        }
        ("profile", "disable") => {
            let profile = load_profile_for_command(db, command).await?;
            set_profile_enabled(db, profile.id, false).await?;
            respond_ephemeral(ctx, command, "Profile disabled.").await?;
            Ok(AdminCommandResult {
                changed_config: true,
            })
        }
        ("profile", "update") => {
            let profile = load_profile_for_command(db, command).await?;
            let scan_interval_secs = option_string(&invocation.options, "scan_interval")
                .map(parse_duration_minutes)
                .transpose()?
                .map(|minutes| minutes * 60);
            let full_sync_interval_secs = option_string(&invocation.options, "full_sync_interval")
                .map(parse_duration_minutes)
                .transpose()?
                .map(|minutes| minutes * 60);
            update_profile(
                db,
                profile.id,
                ProfileUpdate {
                    wynn_guild_name: option_string(&invocation.options, "wynn_guild_name")
                        .map(str::to_string),
                    scan_interval_secs,
                    full_sync_interval_secs,
                },
            )
            .await?;
            respond_ephemeral(ctx, command, "Profile updated.").await?;
            Ok(AdminCommandResult {
                changed_config: true,
            })
        }
        ("roles", "add") => {
            let profile = load_profile_for_command(db, command).await?;
            let guild_scope = parse_guild_scope(
                option_string(&invocation.options, "guild_scope").context("Missing guild_scope")?,
            )?;
            let role_kind =
                parse_role_kind(option_string(&invocation.options, "role_kind").context("Missing role_kind")?)?;
            let role_id = resolve_role_binding_id(&invocation.options, guild_scope)?;
            match guild_scope {
                GuildScope::Source => validate_source_role(ctx, profile.source_guild_id, role_id).await?,
                GuildScope::Ops => validate_ops_role(ctx, profile.ops_guild_id, role_id).await?,
            }
            upsert_role(db, profile.id, guild_scope, role_kind, role_id).await?;
            respond_ephemeral(ctx, command, "Role binding saved.").await?;
            Ok(AdminCommandResult {
                changed_config: true,
            })
        }
        ("roles", "remove") => {
            let profile = load_profile_for_command(db, command).await?;
            let guild_scope = parse_guild_scope(
                option_string(&invocation.options, "guild_scope").context("Missing guild_scope")?,
            )?;
            let role_kind =
                parse_role_kind(option_string(&invocation.options, "role_kind").context("Missing role_kind")?)?;
            let role_id = resolve_role_binding_id(&invocation.options, guild_scope)?;
            let removed = remove_role(db, profile.id, guild_scope, role_kind, role_id).await?;
            respond_ephemeral(
                ctx,
                command,
                if removed > 0 {
                    "Role binding removed."
                } else {
                    "No matching role binding was found."
                },
            )
            .await?;
            Ok(AdminCommandResult {
                changed_config: removed > 0,
            })
        }
        ("roles", "list") => {
            let profile = load_profile_for_command(db, command).await?;
            respond_ephemeral(ctx, command, format_profile_summary(&profile)).await?;
            Ok(AdminCommandResult {
                changed_config: false,
            })
        }
        ("rules", "add") => {
            let profile = load_profile_for_command(db, command).await?;
            let rule_key = option_string(&invocation.options, "rule_key").context("Missing rule_key")?;
            let display_name =
                option_string(&invocation.options, "display_name").context("Missing display_name")?;
            let offset = option_string(&invocation.options, "offset").context("Missing offset")?;
            let destination_channel_id =
                option_channel(&invocation.options, "destination_channel").context("Missing destination_channel")?;
            let ping_role_id = option_role(&invocation.options, "ping_role");
            let message_variant = parse_message_variant(
                option_string(&invocation.options, "message_variant").context("Missing message_variant")?,
            )?;
            let create_review_thread =
                option_bool(&invocation.options, "create_review_thread").unwrap_or(false);

            validate_ops_channel(ctx, profile.ops_guild_id, destination_channel_id).await?;
            if let Some(role_id) = ping_role_id {
                validate_ops_role(ctx, profile.ops_guild_id, role_id).await?;
            }
            add_rule(
                db,
                profile.id,
                rule_key,
                display_name,
                parse_duration_minutes(offset)?,
                destination_channel_id,
                ping_role_id,
                message_variant,
                create_review_thread,
            )
            .await?;
            respond_ephemeral(ctx, command, "Rule added.").await?;
            Ok(AdminCommandResult {
                changed_config: true,
            })
        }
        ("rules", "update") => {
            let profile = load_profile_for_command(db, command).await?;
            let rule_key = option_string(&invocation.options, "rule_key").context("Missing rule_key")?;
            let destination_channel_id = option_channel(&invocation.options, "destination_channel");
            if let Some(channel_id) = destination_channel_id {
                validate_ops_channel(ctx, profile.ops_guild_id, channel_id).await?;
            }
            let ping_role_id = option_role(&invocation.options, "ping_role");
            if let Some(role_id) = ping_role_id {
                validate_ops_role(ctx, profile.ops_guild_id, role_id).await?;
            }
            let clear_ping_role = option_bool(&invocation.options, "clear_ping_role").unwrap_or(false);
            update_rule(
                db,
                profile.id,
                rule_key,
                RuleUpdate {
                    display_name: option_string(&invocation.options, "display_name").map(str::to_string),
                    offset_minutes: option_string(&invocation.options, "offset")
                        .map(parse_duration_minutes)
                        .transpose()?,
                    destination_channel_id,
                    ping_role_id: if clear_ping_role {
                        Some(None)
                    } else {
                        ping_role_id.map(Some)
                    },
                    message_variant: option_string(&invocation.options, "message_variant")
                        .map(parse_message_variant)
                        .transpose()?,
                    create_review_thread: option_bool(&invocation.options, "create_review_thread"),
                },
            )
            .await?;
            respond_ephemeral(ctx, command, "Rule updated.").await?;
            Ok(AdminCommandResult {
                changed_config: true,
            })
        }
        ("rules", "remove") => {
            let profile = load_profile_for_command(db, command).await?;
            let rule_key = option_string(&invocation.options, "rule_key").context("Missing rule_key")?;
            let removed = remove_rule(db, profile.id, rule_key).await?;
            respond_ephemeral(
                ctx,
                command,
                if removed > 0 { "Rule removed." } else { "No matching rule was found." },
            )
            .await?;
            Ok(AdminCommandResult {
                changed_config: removed > 0,
            })
        }
        ("rules", "enable") => {
            let profile = load_profile_for_command(db, command).await?;
            let rule_key = option_string(&invocation.options, "rule_key").context("Missing rule_key")?;
            set_rule_enabled(db, profile.id, rule_key, true).await?;
            respond_ephemeral(ctx, command, "Rule enabled.").await?;
            Ok(AdminCommandResult {
                changed_config: true,
            })
        }
        ("rules", "disable") => {
            let profile = load_profile_for_command(db, command).await?;
            let rule_key = option_string(&invocation.options, "rule_key").context("Missing rule_key")?;
            set_rule_enabled(db, profile.id, rule_key, false).await?;
            respond_ephemeral(ctx, command, "Rule disabled.").await?;
            Ok(AdminCommandResult {
                changed_config: true,
            })
        }
        ("rules", "move") => {
            let profile = load_profile_for_command(db, command).await?;
            let rule_key = option_string(&invocation.options, "rule_key").context("Missing rule_key")?;
            let position = option_int(&invocation.options, "position").context("Missing position")?;
            move_rule(db, profile.id, rule_key, position as i32).await?;
            respond_ephemeral(ctx, command, "Rule order updated.").await?;
            Ok(AdminCommandResult {
                changed_config: true,
            })
        }
        ("rules", "list") => {
            let profile = load_profile_for_command(db, command).await?;
            let rules = profile
                .reminder_rules
                .iter()
                .map(|rule| {
                    format!(
                        "`{}` enabled={} offset={}m channel=<#{}> ping={} variant={} thread={}",
                        rule.rule_key,
                        rule.enabled,
                        rule.offset_minutes,
                        rule.destination_channel_id.get(),
                        rule.ping_role_id
                            .map(|role_id| format!("<@&{}>", role_id.get()))
                            .unwrap_or_else(|| "none".to_string()),
                        rule.message_variant.as_str(),
                        rule.create_review_thread
                    )
                })
                .collect::<Vec<_>>();
            respond_ephemeral(
                ctx,
                command,
                if rules.is_empty() {
                    "No reminder rules configured.".to_string()
                } else {
                    rules.join("\n")
                },
            )
            .await?;
            Ok(AdminCommandResult {
                changed_config: false,
            })
        }
        ("commands", "set") => {
            let profile = load_profile_for_command(db, command).await?;
            let command_key = parse_command_key(
                option_string(&invocation.options, "command_key").context("Missing command_key")?,
            )?;
            let access_policy = option_string(&invocation.options, "access_policy")
                .map(parse_access_policy)
                .transpose()?;
            set_command_config(
                db,
                profile.id,
                command_key,
                option_bool(&invocation.options, "enabled"),
                access_policy,
                option_bool(&invocation.options, "allow_text_aliases"),
            )
            .await?;
            respond_ephemeral(ctx, command, "Command policy updated.").await?;
            Ok(AdminCommandResult {
                changed_config: true,
            })
        }
        ("commands", "list") => {
            let profile = load_profile_for_command(db, command).await?;
            let commands = profile
                .commands
                .values()
                .map(|cfg| {
                    format!(
                        "`{}` enabled={} access={} text_aliases={}",
                        cfg.key.as_str(),
                        cfg.enabled,
                        cfg.access_policy.as_str(),
                        cfg.allow_text_aliases
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            respond_ephemeral(ctx, command, commands).await?;
            Ok(AdminCommandResult {
                changed_config: false,
            })
        }
        ("templates", "show") => {
            let profile = load_profile_for_command(db, command).await?;
            let rule_key = option_string(&invocation.options, "rule_key").context("Missing rule_key")?;
            let field = parse_template_field(
                option_string(&invocation.options, "field").context("Missing field")?,
            )?;
            let rule = get_rule(db, profile.id, rule_key).await?.context("Rule not found")?;
            let content = match field {
                TemplateField::MessageBody => rule.message_body_template,
                TemplateField::ThreadIntro => rule
                    .thread_intro_template
                    .unwrap_or_else(|| "<empty>".to_string()),
            };
            respond_ephemeral(ctx, command, format!("```text\n{}\n```", content)).await?;
            Ok(AdminCommandResult {
                changed_config: false,
            })
        }
        ("templates", "set") => {
            let profile = load_profile_for_command(db, command).await?;
            let rule_key = option_string(&invocation.options, "rule_key").context("Missing rule_key")?;
            let field = parse_template_field(
                option_string(&invocation.options, "field").context("Missing field")?,
            )?;
            let content = option_string(&invocation.options, "content").context("Missing content")?;
            set_rule_template(db, profile.id, rule_key, field, Some(content)).await?;
            respond_ephemeral(ctx, command, "Template updated.").await?;
            Ok(AdminCommandResult {
                changed_config: true,
            })
        }
        ("templates", "reset") => {
            let profile = load_profile_for_command(db, command).await?;
            let rule_key = option_string(&invocation.options, "rule_key").context("Missing rule_key")?;
            let field = parse_template_field(
                option_string(&invocation.options, "field").context("Missing field")?,
            )?;
            set_rule_template(db, profile.id, rule_key, field, None).await?;
            respond_ephemeral(ctx, command, "Template reset to default.").await?;
            Ok(AdminCommandResult {
                changed_config: true,
            })
        }
        _ => {
            let profile_count = load_managed_profiles(db).await?.len();
            respond_ephemeral(
                ctx,
                command,
                format!(
                    "Unknown admin command `{}`/`{}`. Loaded profiles: {}.",
                    invocation.group, invocation.subcommand, profile_count
                ),
            )
            .await?;
            Ok(AdminCommandResult {
                changed_config: false,
            })
        }
    }
}
