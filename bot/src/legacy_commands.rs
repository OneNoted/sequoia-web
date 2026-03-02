use anyhow::{Result, bail};

pub async fn run() -> Result<()> {
    bail!(
        "Legacy command mode is not available in this repository. Leave BOT_ENABLE_LEGACY_COMMANDS=false."
    )
}
