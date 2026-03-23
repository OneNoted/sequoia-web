use std::collections::{HashMap, HashSet};
use std::time::Duration;

use serenity::all::{ChannelId, GuildId, RoleId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GuildScope {
    Source,
    Ops,
}

impl GuildScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Source => "source",
            Self::Ops => "ops",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "source" => Some(Self::Source),
            "ops" => Some(Self::Ops),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoleKind {
    Recruit,
    Promoted,
    Operator,
    Subscription,
}

impl RoleKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Recruit => "recruit",
            Self::Promoted => "promoted",
            Self::Operator => "operator",
            Self::Subscription => "subscription",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "recruit" => Some(Self::Recruit),
            "promoted" => Some(Self::Promoted),
            "operator" => Some(Self::Operator),
            "subscription" => Some(Self::Subscription),
            _ => None,
        }
    }

    pub fn is_source_scoped(self) -> bool {
        matches!(self, Self::Recruit | Self::Promoted)
    }

    pub fn is_singleton_ops_role(self) -> bool {
        matches!(self, Self::Operator | Self::Subscription)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CommandKey {
    NotifyReminders,
    PreviewReminder,
    CheckUnhandled,
    RunCheck,
    RunCheckHere,
    TestReviewThread,
    PlayerStats,
}

impl CommandKey {
    pub const ALL: [Self; 7] = [
        Self::NotifyReminders,
        Self::PreviewReminder,
        Self::CheckUnhandled,
        Self::RunCheck,
        Self::RunCheckHere,
        Self::TestReviewThread,
        Self::PlayerStats,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotifyReminders => "notify-reminders",
            Self::PreviewReminder => "preview-reminder",
            Self::CheckUnhandled => "check-unhandled",
            Self::RunCheck => "run-check",
            Self::RunCheckHere => "run-check-here",
            Self::TestReviewThread => "test-review-thread",
            Self::PlayerStats => "player-stats",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "notify-reminders" => Some(Self::NotifyReminders),
            "preview-reminder" => Some(Self::PreviewReminder),
            "check-unhandled" => Some(Self::CheckUnhandled),
            "run-check" => Some(Self::RunCheck),
            "run-check-here" => Some(Self::RunCheckHere),
            "test-review-thread" => Some(Self::TestReviewThread),
            "player-stats" => Some(Self::PlayerStats),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessPolicy {
    Everyone,
    OperatorRole,
    ManageGuild,
}

impl AccessPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Everyone => "everyone",
            Self::OperatorRole => "operator_role",
            Self::ManageGuild => "manage_guild",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "everyone" => Some(Self::Everyone),
            "operator_role" => Some(Self::OperatorRole),
            "manage_guild" => Some(Self::ManageGuild),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageVariant {
    Reminder,
    Escalation,
}

impl MessageVariant {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Reminder => "reminder",
            Self::Escalation => "escalation",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "reminder" => Some(Self::Reminder),
            "escalation" => Some(Self::Escalation),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ManagedCommandConfig {
    pub key: CommandKey,
    pub enabled: bool,
    pub access_policy: AccessPolicy,
    pub allow_text_aliases: bool,
}

#[derive(Clone, Debug)]
pub struct ReminderRule {
    pub id: i64,
    pub rule_key: String,
    pub display_name: String,
    pub enabled: bool,
    pub sort_order: i32,
    pub offset_minutes: i64,
    pub destination_channel_id: ChannelId,
    pub ping_role_id: Option<RoleId>,
    pub message_variant: MessageVariant,
    pub create_review_thread: bool,
    pub message_body_template: String,
    pub thread_intro_template: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ManagedProfile {
    pub id: i64,
    pub ops_guild_id: GuildId,
    pub source_guild_id: GuildId,
    pub wynn_guild_name: String,
    pub enabled: bool,
    pub scan_interval: Duration,
    pub full_sync_interval: Duration,
    pub recruit_role_ids: HashSet<RoleId>,
    pub promoted_role_ids: HashSet<RoleId>,
    pub operator_role_id: Option<RoleId>,
    pub subscription_role_id: Option<RoleId>,
    pub commands: HashMap<CommandKey, ManagedCommandConfig>,
    pub reminder_rules: Vec<ReminderRule>,
}

impl ManagedProfile {
    pub fn command_config(&self, key: CommandKey) -> Option<&ManagedCommandConfig> {
        self.commands.get(&key)
    }

    pub fn enabled_rules(&self) -> impl Iterator<Item = &ReminderRule> {
        self.reminder_rules.iter().filter(|rule| rule.enabled)
    }

    pub fn rule_by_key(&self, rule_key: &str) -> Option<&ReminderRule> {
        self.reminder_rules
            .iter()
            .find(|rule| rule.rule_key.eq_ignore_ascii_case(rule_key))
    }

    pub fn first_enabled_rule(&self) -> Option<&ReminderRule> {
        self.enabled_rules().next()
    }

    pub fn first_thread_rule(&self) -> Option<&ReminderRule> {
        self.enabled_rules().find(|rule| rule.create_review_thread)
    }

    pub fn has_required_roles(&self) -> bool {
        !self.recruit_role_ids.is_empty() && !self.promoted_role_ids.is_empty()
    }
}
