use laravel::auth::Auth;
use laravel::model::update;
use laravel::prelude::*;
use laravel::view::View;

use crate::http::handlers::dashboard;
use crate::models::{LoginLink, User};

async fn pending_link(token: &str) -> laravel::Result<LoginLink> {
    let Some(link) = LoginLink::find_by_token(token).await? else {
        laravel::abort!(404);
    };

    if link.is_expired() || link.is_consumed() {
        laravel::abort!(404);
    }

    Ok(link)
}

pub async fn show(Params(token): Params<String>) -> laravel::Result<View> {
    let link = pending_link(&token).await?;
    let user = User::find(link.user_id).await?.or_abort(404)?;

    Ok(view(
        "auth.login_link",
        data! {
            token,
            name => user.name,
        },
    ))
}

pub async fn store(Params(token): Params<String>, auth: Auth<User>) -> laravel::Result<Redirect> {
    let link = pending_link(&token).await?;
    let user = User::find(link.user_id).await?.or_abort(404)?;

    // Claim the link atomically so two concurrent confirmations cannot both sign in.
    let consumed = update!(LoginLink::query().filter(
        LoginLink::id.eq(link.id) & LoginLink::consumed_at.is_null()
    ) {
        consumed_at: laravel::now()
    })
    .await?;

    if consumed == 0 {
        laravel::abort!(404);
    }

    auth.login(&user).await?;

    Ok(redirect!(dashboard::show).with("status", "Signed in with your SSH key."))
}
