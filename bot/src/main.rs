mod activity_chart;
mod admin_commands;
mod app;
mod command_registry;
mod config_store;
mod legacy_commands;
mod managed_profile;
mod rule_engine;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    app::run().await
}
