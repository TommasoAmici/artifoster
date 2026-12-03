use laravel::auth::Auth;
use laravel::auth::social::{self, Provider};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::view::View;

use crate::config::services::Social;
use crate::http::handlers::dashboard;
use crate::models::User;

#[laravel::auth::page(login)]
pub async fn show_login() -> View {
    let config = laravel::config();
    let social = config.section::<Social>();

    view(
        "auth.login",
        data! {
            dev_login => config.app.env.is_local(),
            github => social.github_client_id.is_some(),
            google => social.google_client_id.is_some(),
        },
    )
}

pub async fn redirect(Params(provider): Params<Provider>) -> laravel::Result<Redirect> {
    social::redirect(provider)
}

pub async fn callback(Params(provider): Params<Provider>, auth: Auth<User>) -> laravel::Result<Redirect> {
    let profile = match social::user(provider).await {
        Ok(profile) => profile,
        Err(social::Error::Denied) => return Ok(Redirect::to("/login")),
        Err(error) => return Err(error.into()),
    };

    let Some(user) = find_or_create_user(&profile).await? else {
        return Ok(redirect!(show_login).with("status", "We couldn't confirm your email address."));
    };

    auth.login(&user).remember(true).await?;

    Ok(Redirect::intended(dashboard::show, ()))
}

#[laravel::input]
#[validate(anyone)]
pub struct DevLogin {
    #[validate(required, max_length(100))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
}

pub async fn dev_login(auth: Auth<User>, Valid(input): Valid<DevLogin>) -> laravel::Result<Redirect> {
    laravel::abort_unless(laravel::config().app.env.is_local(), 404)?;

    let user = match User::first_where(User::email.eq(&input.email)).await? {
        Some(user) => user,
        None => {
            create!(User {
                name: input.name,
                email: input.email,
                email_verified_at: laravel::now(),
                password: "password",
            })
            .await?
        }
    };

    auth.login(&user).await?;

    Ok(Redirect::intended(dashboard::show, ()))
}

pub async fn logout(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;

    Ok(Redirect::to("/"))
}

async fn find_or_create_user(profile: &social::User) -> laravel::Result<Option<User>> {
    let linked = User::first_where(User::provider.eq(&profile.provider) & User::provider_id.eq(&profile.id)).await?;

    if linked.is_some() {
        return Ok(linked);
    }

    let Some(email) = profile.verified_email() else {
        return Ok(None);
    };

    if let Some(mut user) = User::first_where(User::email.eq(email)).await? {
        if user.email_verified_at.is_none() || user.provider.is_none() {
            update!(user {
                password: None,
                email_verified_at: laravel::now(),
                provider: Some(profile.provider.clone()),
                provider_id: Some(profile.id.clone()),
            })
            .await?;
        }

        return Ok(Some(user));
    }

    let user = create!(User {
        name: profile.name.as_deref().unwrap_or(email),
        email,
        email_verified_at: laravel::now(),
        provider: &profile.provider,
        provider_id: &profile.id,
    })
    .await?;

    Ok(Some(user))
}
