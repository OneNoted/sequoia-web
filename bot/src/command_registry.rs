use std::collections::HashSet;

use anyhow::Result;
use serenity::all::{CommandOptionType, CreateCommand, CreateCommandOption, GuildId, Permissions};
use serenity::prelude::Context as DiscordContext;

use crate::managed_profile::{CommandKey, ManagedProfile};

const ADMIN_COMMAND_NAME: &str = "bot-admin";

fn string_choice_option(
    name: &str,
    description: &str,
    choices: &[(&str, &str)],
    required: bool,
) -> CreateCommandOption {
    let mut option = CreateCommandOption::new(CommandOptionType::String, name, description)
        .required(required);
    for (label, value) in choices {
        option = option.add_string_choice(*label, *value);
    }
    option
}

pub fn build_admin_command() -> CreateCommand {
    let profile_group = CreateCommandOption::new(
        CommandOptionType::SubCommandGroup,
        "profile",
        "Manage the bot profile for this management guild",
    )
    .add_sub_option(
        CreateCommandOption::new(CommandOptionType::SubCommand, "init", "Create a new managed profile")
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "source_guild_id",
                    "Public source guild ID to monitor",
                )
                .required(true),
            )
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "wynn_guild_name",
                    "Optional Wynn guild name override",
                )
                .required(false),
            ),
    )
    .add_sub_option(CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "show",
        "Show the current profile configuration",
    ))
    .add_sub_option(CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "enable",
        "Enable background sync and reminders for this profile",
    ))
    .add_sub_option(CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "disable",
        "Disable background sync and reminders for this profile",
    ))
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::SubCommand,
            "update",
            "Update Wynn guild name and scheduler intervals",
        )
        .add_sub_option(
            CreateCommandOption::new(
                CommandOptionType::String,
                "wynn_guild_name",
                "Optional Wynn guild name override",
            )
            .required(false),
        )
        .add_sub_option(
            CreateCommandOption::new(
                CommandOptionType::String,
                "scan_interval",
                "Scan interval like 5m, 15m, or 1h",
            )
            .required(false),
        )
        .add_sub_option(
            CreateCommandOption::new(
                CommandOptionType::String,
                "full_sync_interval",
                "Full sync interval like 15m or 1h",
            )
            .required(false),
        ),
    );

    let roles_group = CreateCommandOption::new(
        CommandOptionType::SubCommandGroup,
        "roles",
        "Manage source and ops role bindings",
    )
    .add_sub_option(
        CreateCommandOption::new(CommandOptionType::SubCommand, "add", "Add a role binding")
            .add_sub_option(string_choice_option(
                "guild_scope",
                "Which guild this role belongs to",
                &[("Source", "source"), ("Ops", "ops")],
                true,
            ))
            .add_sub_option(string_choice_option(
                "role_kind",
                "What this role is used for",
                &[
                    ("Recruit", "recruit"),
                    ("Promoted", "promoted"),
                    ("Operator", "operator"),
                    ("Subscription", "subscription"),
                ],
                true,
            ))
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::Role,
                    "role",
                    "Ops-guild role to bind when guild_scope=ops",
                )
                .required(false),
            )
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "role_id",
                    "Numeric role ID, required for source-guild roles",
                )
                .required(false),
            ),
    )
    .add_sub_option(
        CreateCommandOption::new(CommandOptionType::SubCommand, "remove", "Remove a role binding")
            .add_sub_option(string_choice_option(
                "guild_scope",
                "Which guild this role belongs to",
                &[("Source", "source"), ("Ops", "ops")],
                true,
            ))
            .add_sub_option(string_choice_option(
                "role_kind",
                "What this role is used for",
                &[
                    ("Recruit", "recruit"),
                    ("Promoted", "promoted"),
                    ("Operator", "operator"),
                    ("Subscription", "subscription"),
                ],
                true,
            ))
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::Role,
                    "role",
                    "Ops-guild role to remove when guild_scope=ops",
                )
                .required(false),
            )
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "role_id",
                    "Numeric role ID, required for source-guild roles",
                )
                .required(false),
            ),
    )
    .add_sub_option(CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "list",
        "List configured role bindings",
    ));

    let rules_group = CreateCommandOption::new(
        CommandOptionType::SubCommandGroup,
        "rules",
        "Manage reminder and escalation rules",
    )
    .add_sub_option(
        CreateCommandOption::new(CommandOptionType::SubCommand, "add", "Add a reminder rule")
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "rule_key",
                    "Immutable rule key like day4-reminder",
                )
                .required(true),
            )
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "display_name",
                    "Human-readable rule label",
                )
                .required(true),
            )
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "offset",
                    "Delay like 4d, 12h, or 90m",
                )
                .required(true),
            )
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::Channel,
                    "destination_channel",
                    "Ops channel to send this alert to",
                )
                .required(true),
            )
            .add_sub_option(string_choice_option(
                "message_variant",
                "Reminder or escalation presentation",
                &[("Reminder", "reminder"), ("Escalation", "escalation")],
                true,
            ))
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::Role,
                    "ping_role",
                    "Optional ops role to mention",
                )
                .required(false),
            )
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::Boolean,
                    "create_review_thread",
                    "Create a review thread when this rule fires",
                )
                .required(false),
            ),
    )
    .add_sub_option(
        CreateCommandOption::new(CommandOptionType::SubCommand, "update", "Update a reminder rule")
            .add_sub_option(
                CreateCommandOption::new(CommandOptionType::String, "rule_key", "Rule key")
                    .required(true),
            )
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "display_name",
                    "New display name",
                )
                .required(false),
            )
            .add_sub_option(
                CreateCommandOption::new(CommandOptionType::String, "offset", "New delay spec")
                    .required(false),
            )
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::Channel,
                    "destination_channel",
                    "New destination channel",
                )
                .required(false),
            )
            .add_sub_option(
                CreateCommandOption::new(CommandOptionType::Role, "ping_role", "New ping role")
                    .required(false),
            )
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::Boolean,
                    "clear_ping_role",
                    "Clear the ping role binding",
                )
                .required(false),
            )
            .add_sub_option(string_choice_option(
                "message_variant",
                "Reminder or escalation presentation",
                &[("Reminder", "reminder"), ("Escalation", "escalation")],
                false,
            ))
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::Boolean,
                    "create_review_thread",
                    "Create or remove review thread creation",
                )
                .required(false),
            ),
    )
    .add_sub_option(
        CreateCommandOption::new(CommandOptionType::SubCommand, "remove", "Delete a reminder rule")
            .add_sub_option(
                CreateCommandOption::new(CommandOptionType::String, "rule_key", "Rule key")
                    .required(true),
            ),
    )
    .add_sub_option(
        CreateCommandOption::new(CommandOptionType::SubCommand, "enable", "Enable a reminder rule")
            .add_sub_option(
                CreateCommandOption::new(CommandOptionType::String, "rule_key", "Rule key")
                    .required(true),
            ),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::SubCommand,
            "disable",
            "Disable a reminder rule",
        )
        .add_sub_option(
            CreateCommandOption::new(CommandOptionType::String, "rule_key", "Rule key")
                .required(true),
        ),
    )
    .add_sub_option(
        CreateCommandOption::new(CommandOptionType::SubCommand, "move", "Move a rule in the execution order")
            .add_sub_option(
                CreateCommandOption::new(CommandOptionType::String, "rule_key", "Rule key")
                    .required(true),
            )
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::Integer,
                    "position",
                    "1-based position in the rule list",
                )
                .required(true)
                .min_int_value(1),
            ),
    )
    .add_sub_option(CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "list",
        "List reminder rules",
    ));

    let commands_group = CreateCommandOption::new(
        CommandOptionType::SubCommandGroup,
        "commands",
        "Manage operator command access and text aliases",
    )
    .add_sub_option(
        CreateCommandOption::new(CommandOptionType::SubCommand, "set", "Update a command policy")
            .add_sub_option(string_choice_option(
                "command_key",
                "Command to update",
                &[
                    ("notify-reminders", "notify-reminders"),
                    ("preview-reminder", "preview-reminder"),
                    ("check-unhandled", "check-unhandled"),
                    ("run-check", "run-check"),
                    ("run-check-here", "run-check-here"),
                    ("test-review-thread", "test-review-thread"),
                    ("player-stats", "player-stats"),
                ],
                true,
            ))
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::Boolean,
                    "enabled",
                    "Whether the command should be registered and usable",
                )
                .required(false),
            )
            .add_sub_option(string_choice_option(
                "access_policy",
                "Who can use this command",
                &[
                    ("everyone", "everyone"),
                    ("operator_role", "operator_role"),
                    ("manage_guild", "manage_guild"),
                ],
                false,
            ))
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::Boolean,
                    "allow_text_aliases",
                    "Whether the legacy text aliases should work",
                )
                .required(false),
            ),
    )
    .add_sub_option(CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "list",
        "List command policies",
    ));

    let templates_group = CreateCommandOption::new(
        CommandOptionType::SubCommandGroup,
        "templates",
        "Manage editable message templates",
    )
    .add_sub_option(
        CreateCommandOption::new(CommandOptionType::SubCommand, "show", "Show a rule template")
            .add_sub_option(
                CreateCommandOption::new(CommandOptionType::String, "rule_key", "Rule key")
                    .required(true),
            )
            .add_sub_option(string_choice_option(
                "field",
                "Template field to inspect",
                &[("message_body", "message_body"), ("thread_intro", "thread_intro")],
                true,
            )),
    )
    .add_sub_option(
        CreateCommandOption::new(CommandOptionType::SubCommand, "set", "Set a rule template")
            .add_sub_option(
                CreateCommandOption::new(CommandOptionType::String, "rule_key", "Rule key")
                    .required(true),
            )
            .add_sub_option(string_choice_option(
                "field",
                "Template field to update",
                &[("message_body", "message_body"), ("thread_intro", "thread_intro")],
                true,
            ))
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "content",
                    "Template content with placeholders",
                )
                .required(true),
            ),
    )
    .add_sub_option(
        CreateCommandOption::new(CommandOptionType::SubCommand, "reset", "Reset a rule template to the default")
            .add_sub_option(
                CreateCommandOption::new(CommandOptionType::String, "rule_key", "Rule key")
                    .required(true),
            )
            .add_sub_option(string_choice_option(
                "field",
                "Template field to reset",
                &[("message_body", "message_body"), ("thread_intro", "thread_intro")],
                true,
            )),
    );

    CreateCommand::new(ADMIN_COMMAND_NAME)
        .description("Manage bot configuration")
        .default_member_permissions(Permissions::MANAGE_GUILD)
        .dm_permission(false)
        .add_option(profile_group)
        .add_option(roles_group)
        .add_option(rules_group)
        .add_option(commands_group)
        .add_option(templates_group)
}

fn command_enabled(profile: &ManagedProfile, key: CommandKey) -> bool {
    profile
        .command_config(key)
        .map(|cfg| cfg.enabled)
        .unwrap_or(false)
}

fn build_notify_command() -> CreateCommand {
    CreateCommand::new("notify-reminders")
        .description("Subscribe or unsubscribe from reminder notifications")
        .dm_permission(false)
        .add_option(string_choice_option(
            "mode",
            "Action: toggle, on, off, or status",
            &[
                ("Toggle", "toggle"),
                ("On", "on"),
                ("Off", "off"),
                ("Status", "status"),
            ],
            false,
        ))
}

fn build_preview_command() -> CreateCommand {
    CreateCommand::new("preview-reminder")
        .description("Preview a configured reminder rule")
        .dm_permission(false)
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::String,
                "rule_key",
                "Optional rule key; defaults to the first enabled rule",
            )
            .required(false),
        )
}

fn build_unhandled_command() -> CreateCommand {
    CreateCommand::new("check-unhandled")
        .description("List tracked recruits over a custom day threshold")
        .dm_permission(false)
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::Integer,
                "day",
                "Threshold day to check",
            )
            .required(false)
            .min_int_value(1)
            .max_int_value(365),
        )
}

fn build_run_check_command() -> CreateCommand {
    CreateCommand::new("run-check")
        .description("Run a full sync and alert scan now")
        .dm_permission(false)
}

fn build_run_check_here_command() -> CreateCommand {
    CreateCommand::new("run-check-here")
        .description("Preview due alerts in the current channel")
        .dm_permission(false)
}

fn build_test_review_thread_command() -> CreateCommand {
    CreateCommand::new("test-review-thread")
        .description("Create a real review thread for a tracked recruit")
        .dm_permission(false)
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::String,
                "target",
                "Tracked recruit Wynn username or Discord user ID",
            )
            .required(true),
        )
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::String,
                "rule_key",
                "Optional rule key; defaults to the first thread-creating rule",
            )
            .required(false),
        )
}

fn build_player_stats_command() -> CreateCommand {
    CreateCommand::new("player-stats")
        .description("Render paged charts for a tracked player")
        .dm_permission(false)
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::String,
                "username",
                "Wynn username to chart",
            )
            .required(true),
        )
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::Integer,
                "page",
                "Page number to render",
            )
            .required(false)
            .min_int_value(1)
            .max_int_value(4),
        )
}

pub fn build_operator_commands(profile: &ManagedProfile) -> Vec<CreateCommand> {
    let mut commands = Vec::new();
    if command_enabled(profile, CommandKey::NotifyReminders) {
        commands.push(build_notify_command());
    }
    if command_enabled(profile, CommandKey::PreviewReminder) {
        commands.push(build_preview_command());
    }
    if command_enabled(profile, CommandKey::CheckUnhandled) {
        commands.push(build_unhandled_command());
    }
    if command_enabled(profile, CommandKey::RunCheck) {
        commands.push(build_run_check_command());
    }
    if command_enabled(profile, CommandKey::RunCheckHere) {
        commands.push(build_run_check_here_command());
    }
    if command_enabled(profile, CommandKey::TestReviewThread) {
        commands.push(build_test_review_thread_command());
    }
    if command_enabled(profile, CommandKey::PlayerStats) {
        commands.push(build_player_stats_command());
    }
    commands
}

fn commands_for_guild(
    guild_id: GuildId,
    profiles: &[ManagedProfile],
    admin_command: &CreateCommand,
    source_guild_ids: &HashSet<GuildId>,
) -> Vec<CreateCommand> {
    if let Some(profile) = profiles.iter().find(|profile| profile.ops_guild_id == guild_id) {
        let mut commands = vec![admin_command.clone()];
        commands.extend(build_operator_commands(profile));
        commands
    } else if source_guild_ids.contains(&guild_id) {
        Vec::new()
    } else {
        vec![admin_command.clone()]
    }
}

pub async fn sync_guild_commands(
    ctx: &DiscordContext,
    known_guild_ids: &[GuildId],
    profiles: &[ManagedProfile],
) -> Result<()> {
    let admin_command = build_admin_command();
    let ops_guild_ids = profiles.iter().map(|profile| profile.ops_guild_id).collect::<HashSet<_>>();
    let source_guild_ids = profiles
        .iter()
        .map(|profile| profile.source_guild_id)
        .collect::<HashSet<_>>();

    for guild_id in known_guild_ids.iter().copied() {
        if source_guild_ids.contains(&guild_id) {
            // Source guilds host recruit/member tracking only. Best-effort command clearing
            // can be handled separately without blocking the scheduler.
            continue;
        }
        let commands = commands_for_guild(guild_id, profiles, &admin_command, &source_guild_ids);

        if let Err(err) = guild_id.set_commands(&ctx.http, commands).await {
            tracing::warn!("Failed to register commands for guild {guild_id}: {err}");
        }
    }

    // Clean ops guilds that might not have been in ready.guilds when the cache first loaded.
    for guild_id in ops_guild_ids {
        if known_guild_ids.contains(&guild_id) {
            continue;
        }
        if let Some(profile) = profiles.iter().find(|profile| profile.ops_guild_id == guild_id) {
            let mut commands = vec![admin_command.clone()];
            commands.extend(build_operator_commands(profile));
            if let Err(err) = guild_id.set_commands(&ctx.http, commands).await {
                tracing::warn!("Failed to register commands for ops guild {guild_id}: {err}");
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};
    use std::time::Duration;

    use serde_json::Value;
    use serenity::all::{ChannelId, GuildId};

    use super::{build_admin_command, commands_for_guild};
    use crate::managed_profile::{
        AccessPolicy, CommandKey, ManagedCommandConfig, ManagedProfile, MessageVariant, ReminderRule,
    };

    fn test_profile() -> ManagedProfile {
        let mut commands = HashMap::new();
        for key in CommandKey::ALL {
            commands.insert(
                key,
                ManagedCommandConfig {
                    key,
                    enabled: !matches!(key, CommandKey::RunCheckHere),
                    access_policy: if matches!(key, CommandKey::NotifyReminders) {
                        AccessPolicy::Everyone
                    } else {
                        AccessPolicy::ManageGuild
                    },
                    allow_text_aliases: true,
                },
            );
        }

        ManagedProfile {
            id: 1,
            ops_guild_id: GuildId::new(100),
            source_guild_id: GuildId::new(200),
            wynn_guild_name: "Sequoia".to_string(),
            enabled: true,
            scan_interval: Duration::from_secs(300),
            full_sync_interval: Duration::from_secs(900),
            recruit_role_ids: HashSet::new(),
            promoted_role_ids: HashSet::new(),
            operator_role_id: None,
            subscription_role_id: None,
            commands,
            reminder_rules: vec![ReminderRule {
                id: 1,
                rule_key: "day4-reminder".to_string(),
                display_name: "Day 4 Reminder".to_string(),
                enabled: true,
                sort_order: 0,
                offset_minutes: 4 * 24 * 60,
                destination_channel_id: ChannelId::new(300),
                ping_role_id: None,
                message_variant: MessageVariant::Reminder,
                create_review_thread: true,
                message_body_template: "hello".to_string(),
                thread_intro_template: Some("thread".to_string()),
            }],
        }
    }

    fn command_names(commands: &[serenity::all::CreateCommand]) -> Vec<String> {
        commands
            .iter()
            .map(|command| {
                let value = serde_json::to_value(command).expect("create command should serialize");
                match value {
                    Value::Object(fields) => fields
                        .get("name")
                        .and_then(Value::as_str)
                        .expect("create command should include name")
                        .to_string(),
                    _ => panic!("create command should serialize as an object"),
                }
            })
            .collect()
    }

    #[test]
    fn admin_rules_add_places_required_options_before_optional_ones() {
        let command = serde_json::to_value(build_admin_command())
            .expect("admin command should serialize");
        let options = command["options"]
            .as_array()
            .expect("admin command should include top-level options");
        let rules_group = options
            .iter()
            .find(|option| option["name"] == "rules")
            .expect("rules group should exist");
        let rule_subcommands = rules_group["options"]
            .as_array()
            .expect("rules group should include subcommands");
        let add_rule = rule_subcommands
            .iter()
            .find(|option| option["name"] == "add")
            .expect("rules add should exist");
        let add_options = add_rule["options"]
            .as_array()
            .expect("rules add should include options");

        let mut seen_optional = false;
        for option in add_options {
            let required = option["required"].as_bool().unwrap_or(false);
            if required {
                assert!(
                    !seen_optional,
                    "required option {} appears after an optional option",
                    option["name"].as_str().unwrap_or("<unknown>")
                );
            } else {
                seen_optional = true;
            }
        }
    }

    #[test]
    fn commands_for_guild_keeps_bootstrap_admin_command_in_unmanaged_guilds() {
        let admin = build_admin_command();
        let names = command_names(&commands_for_guild(
            GuildId::new(999),
            &[],
            &admin,
            &HashSet::new(),
        ));

        assert_eq!(names, vec!["bot-admin".to_string()]);
    }

    #[test]
    fn commands_for_guild_registers_admin_and_enabled_operator_commands_for_ops_guild() {
        let admin = build_admin_command();
        let profile = test_profile();
        let source_guild_ids = HashSet::from([profile.source_guild_id]);
        let names = command_names(&commands_for_guild(
            profile.ops_guild_id,
            &[profile],
            &admin,
            &source_guild_ids,
        ));

        assert!(names.contains(&"bot-admin".to_string()));
        assert!(names.contains(&"notify-reminders".to_string()));
        assert!(names.contains(&"preview-reminder".to_string()));
        assert!(!names.contains(&"run-check-here".to_string()));
    }

    #[test]
    fn commands_for_guild_clears_commands_in_source_guilds() {
        let admin = build_admin_command();
        let profile = test_profile();
        let source_guild_ids = HashSet::from([profile.source_guild_id]);
        let names = command_names(&commands_for_guild(
            profile.source_guild_id,
            &[profile],
            &admin,
            &source_guild_ids,
        ));

        assert!(names.is_empty());
    }
}
