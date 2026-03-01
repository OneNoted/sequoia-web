use oauth2::basic::BasicClient;
use oauth2::{EndpointNotSet, EndpointSet};
use sqlx::PgPool;

use crate::config::Environment;

pub type OAuthClient =
    BasicClient<EndpointSet, EndpointNotSet, EndpointNotSet, EndpointNotSet, EndpointSet>;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub oauth_client: OAuthClient,
    pub discord_guild_id: String,
    pub editor_role_ids: Vec<String>,
    pub frontend_url: String,
    pub internal_bot_token: String,
    pub upload_dir: String,
    pub environment: Environment,
}
