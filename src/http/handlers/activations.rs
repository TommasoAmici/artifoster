use laravel::model::update;
use laravel::prelude::*;
use laravel::view::View;

use crate::http::handlers::dashboard;
use crate::models::{DeviceAuthorization, DeviceStatus, User};

#[laravel::input]
#[validate(authenticated)]
pub struct CodeLookup {
    #[validate(required)]
    code: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Decision {
    #[validate(required, one_of("approve", "deny"))]
    decision: String,
}

pub async fn index() -> View {
    view(
        "activate",
        data! {
            code => None::<String>,
            device => None::<String>,
            error_message => None::<String>,
        },
    )
}

pub async fn show(Params(code): Params<String>) -> laravel::Result<View> {
    let normalized = DeviceAuthorization::normalize_code(&code);

    let Some(authorization) = DeviceAuthorization::find_by_user_code(&normalized).await? else {
        return Ok(view(
            "activate",
            data! {
                code => DeviceAuthorization::format_code(&normalized),
                device => None::<String>,
                error_message => Some("That code doesn't match a pending agent login."),
            },
        ));
    };

    let code = DeviceAuthorization::format_code(&normalized);

    if authorization.is_expired() || authorization.status != DeviceStatus::Pending {
        return Ok(view(
            "activate",
            data! {
                code,
                device => None::<String>,
                error_message => Some("This login code has expired or has already been used."),
            },
        ));
    }

    Ok(view(
        "activate",
        data! {
            code,
            device => Some(authorization.device_name),
            error_message => None::<String>,
        },
    ))
}

pub async fn redirect_to_code(Valid(input): Valid<CodeLookup>) -> Redirect {
    let code = DeviceAuthorization::format_code(&input.code);

    Redirect::to(format!("/activate/{code}"))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(code): Params<String>,
    Valid(input): Valid<Decision>,
) -> laravel::Result<Redirect> {
    let Some(mut authorization) = DeviceAuthorization::find_by_user_code(&code).await? else {
        return Ok(redirect!(dashboard::show).with("status", "That login code doesn't exist."));
    };

    if authorization.is_expired() || authorization.status != DeviceStatus::Pending {
        return Ok(redirect!(dashboard::show).with("status", "That login code has expired."));
    }

    if input.decision == "deny" {
        update!(authorization {
            status: DeviceStatus::Denied
        })
        .await?;

        return Ok(redirect!(dashboard::show).with("status", "Agent login denied."));
    }

    update!(authorization {
        status: DeviceStatus::Approved,
        user_id: Some(user.id),
        approved_at: laravel::now(),
    })
    .await?;

    Ok(redirect!(dashboard::show).with("status", "Agent connected. Return to your agent."))
}
