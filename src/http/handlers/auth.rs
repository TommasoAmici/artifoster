use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::view::View;

use crate::models::User;

#[laravel::auth::page(login)]
pub async fn show_login() -> View {
    view("auth.login", data! {})
}

pub async fn logout(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;

    Ok(Redirect::to("/"))
}
