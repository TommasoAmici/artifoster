use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::view::View;

use crate::http::handlers::dashboard;
use crate::models::{DeviceAuthorization, DeviceStatus, SshKey, User};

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
            ssh_key => None::<String>,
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
                ssh_key => None::<String>,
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
                ssh_key => None::<String>,
                error_message => Some("This login code has expired or has already been used."),
            },
        ));
    }

    let ssh_key = authorization.fingerprint.as_ref().map(|fingerprint| {
        let label = authorization.key_label.as_deref().unwrap_or("SSH key");

        format!("{label} ({fingerprint})")
    });

    Ok(view(
        "activate",
        data! {
            code,
            device => Some(authorization.device_name),
            ssh_key,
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

    if let (Some(public_key), Some(fingerprint)) = (&authorization.public_key, &authorization.fingerprint) {
        let label = authorization.key_label.as_deref().unwrap_or("SSH key");

        let existing = SshKey::first_where(SshKey::fingerprint.eq(fingerprint)).await?;

        if let Some(existing) = &existing
            && existing.user_id != user.id
        {
            return Ok(redirect!(dashboard::show).with("status", "That SSH key already belongs to another account."));
        }

        match existing {
            Some(mut existing) => {
                update!(existing {
                    public_key,
                    label,
                    revoked_at: None,
                })
                .await?;
            }
            None => {
                create!(SshKey {
                    user_id: user.id,
                    fingerprint,
                    public_key,
                    label,
                })
                .await?;
            }
        }
    }

    update!(authorization {
        status: DeviceStatus::Approved,
        user_id: Some(user.id),
        approved_at: laravel::now(),
    })
    .await?;

    Ok(redirect!(dashboard::show).with("status", "Agent connected. Return to your agent."))
}
