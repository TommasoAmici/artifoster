use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::view::View;

use super::signups_open;
use crate::models::User;

#[laravel::auth::page(login)]
pub async fn show_login() -> laravel::Result<View> {
    let open = signups_open().await?;

    Ok(view("auth.login", data! { signups_open => open }))
}

pub async fn logout(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;

    Ok(Redirect::to("/"))
}
