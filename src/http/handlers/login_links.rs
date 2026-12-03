use laravel::auth::Auth;
use laravel::model::update;
use laravel::prelude::*;

use crate::http::handlers::dashboard;
use crate::models::{LoginLink, User};

pub async fn show(Params(token): Params<String>, auth: Auth<User>) -> laravel::Result<Redirect> {
    let Some(mut link) = LoginLink::find_by_token(&token).await? else {
        laravel::abort!(404);
    };

    if link.is_expired() || link.is_consumed() {
        laravel::abort!(404);
    }

    let user = User::find(link.user_id).await?.or_abort(404)?;

    update!(link {
        consumed_at: laravel::now()
    })
    .await?;

    auth.login(&user).await?;

    Ok(redirect!(dashboard::show).with("status", "Signed in with your SSH key."))
}
