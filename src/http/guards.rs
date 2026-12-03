use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::{AgentToken, User};

/// Authenticates API requests with the token an agent received after device login.
#[singleton]
pub struct AgentTokens;

impl RequestGuard for AgentTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        let Some(token) = request.bearer_token() else {
            return Ok(None);
        };

        let Some(mut agent) = AgentToken::find_by_plaintext(token).await? else {
            return Ok(None);
        };

        if agent.is_expired() {
            return Ok(None);
        }

        update!(agent {
            last_used_at: laravel::now()
        })
        .await?;

        User::find(agent.user_id).await
    }
}
