use anyhow::{Result, anyhow, bail};

#[derive(Clone, Debug, Default)]
pub struct TemplateContext {
    pub recruit_name: String,
    pub discord_user_mention: String,
    pub discord_user_id: String,
    pub elapsed_days: String,
    pub joined_at_full: String,
    pub joined_at_relative: String,
    pub rule_display_name: String,
    pub review_link: String,
    pub current_raids: String,
    pub raids_since_join: String,
    pub current_wars: String,
    pub wars_since_join: String,
    pub application_region: String,
    pub ping_role_mention: String,
}

pub fn parse_duration_minutes(raw: &str) -> Result<i64> {
    let trimmed = raw.trim();
    if trimmed.len() < 2 {
        bail!("duration must be like 4d, 12h, or 90m");
    }

    let (number, unit) = trimmed.split_at(trimmed.len() - 1);
    let value: i64 = number
        .parse()
        .map_err(|_| anyhow!("duration must start with a number"))?;
    if value < 1 {
        bail!("duration must be positive");
    }

    let minutes = match unit {
        "m" | "M" => value,
        "h" | "H" => value * 60,
        "d" | "D" => value * 60 * 24,
        _ => bail!("duration unit must be m, h, or d"),
    };

    if minutes < 60 {
        bail!("duration must be at least 60 minutes");
    }

    Ok(minutes)
}

pub fn format_metric_value(value: Option<i64>) -> String {
    value
        .map(|inner| inner.to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

pub fn render_template(template: &str, context: &TemplateContext) -> String {
    [
        ("{{recruit_name}}", context.recruit_name.as_str()),
        ("{{discord_user_mention}}", context.discord_user_mention.as_str()),
        ("{{discord_user_id}}", context.discord_user_id.as_str()),
        ("{{elapsed_days}}", context.elapsed_days.as_str()),
        ("{{joined_at_full}}", context.joined_at_full.as_str()),
        ("{{joined_at_relative}}", context.joined_at_relative.as_str()),
        ("{{rule_display_name}}", context.rule_display_name.as_str()),
        ("{{review_link}}", context.review_link.as_str()),
        ("{{current_raids}}", context.current_raids.as_str()),
        ("{{raids_since_join}}", context.raids_since_join.as_str()),
        ("{{current_wars}}", context.current_wars.as_str()),
        ("{{wars_since_join}}", context.wars_since_join.as_str()),
        ("{{application_region}}", context.application_region.as_str()),
        ("{{ping_role_mention}}", context.ping_role_mention.as_str()),
    ]
    .into_iter()
    .fold(template.to_string(), |content, (needle, value)| {
        content.replace(needle, value)
    })
}

#[cfg(test)]
mod tests {
    use super::{TemplateContext, format_metric_value, parse_duration_minutes, render_template};

    #[test]
    fn parse_duration_minutes_supports_days_hours_and_minutes() {
        assert_eq!(parse_duration_minutes("4d").unwrap(), 4 * 24 * 60);
        assert_eq!(parse_duration_minutes("12h").unwrap(), 12 * 60);
        assert_eq!(parse_duration_minutes("90m").unwrap(), 90);
    }

    #[test]
    fn render_template_replaces_known_placeholders() {
        let context = TemplateContext {
            recruit_name: "PlazmaVolt".to_string(),
            discord_user_mention: "<@123>".to_string(),
            elapsed_days: "4".to_string(),
            application_region: "AS".to_string(),
            ..TemplateContext::default()
        };
        let rendered = render_template(
            "Recruit {{recruit_name}} -> {{discord_user_mention}} @ {{elapsed_days}} / {{application_region}}",
            &context,
        );
        assert_eq!(rendered, "Recruit PlazmaVolt -> <@123> @ 4 / AS");
    }

    #[test]
    fn render_template_leaves_unknown_placeholders_as_is() {
        let rendered = render_template("Value {{unknown}} {{recruit_name}}", &TemplateContext::default());
        assert_eq!(rendered, "Value {{unknown}} ");
    }

    #[test]
    fn format_metric_value_uses_unknown_for_missing_values() {
        assert_eq!(format_metric_value(Some(42)), "42");
        assert_eq!(format_metric_value(None), "unknown");
    }
}
