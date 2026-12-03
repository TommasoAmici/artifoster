use laravel::prelude::*;

use crate::http::handlers::dashboard;
use crate::models::{AgentToken, User};

pub async fn destroy(Authenticated(user): Authenticated<User>, agent_token: AgentToken) -> laravel::Result<Redirect> {
    if agent_token.user_id != user.id {
        laravel::abort!(404);
    }

    agent_token.delete().await?;

    Ok(redirect!(dashboard::show).with("status", "Agent disconnected."))
}
