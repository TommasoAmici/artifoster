use laravel::model::update;
use laravel::prelude::*;

use crate::http::handlers::account;
use crate::models::{SshKey, User};

pub async fn destroy(Authenticated(user): Authenticated<User>, mut ssh_key: SshKey) -> laravel::Result<Redirect> {
    if ssh_key.user_id != user.id {
        laravel::abort!(404);
    }

    update!(ssh_key {
        revoked_at: laravel::now()
    })
    .await?;

    Ok(redirect!(account::show).with("status", "SSH key revoked."))
}
