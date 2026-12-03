use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::models::{AgentToken, DeviceAuthorization, DeviceStatus, User};
use crate::support::ssh::parse_public_key;

/// How often the agent should poll for the user's approval, in seconds.
const POLL_INTERVAL: u64 = 2;

#[laravel::input]
pub struct StartLogin {
    name: String,
    #[serde(default)]
    public_key: Option<String>,
}

pub async fn start(Json(input): Json<StartLogin>) -> laravel::Result<Response> {
    let name = input.name.trim();

    if name.is_empty() || name.chars().count() > 100 {
        invalid!(name => "Give the agent a name between 1 and 100 characters.");
    }

    let device_code = format!("dc_{}", laravel::str::random(48));
    let user_code = laravel::str::random(8).to_uppercase();
    let user_code_display = DeviceAuthorization::format_code(&user_code);
    let ssh_key = match input.public_key.as_deref() {
        Some(public_key) => match parse_public_key(public_key) {
            Some(key) => Some(key),
            None => invalid!(public_key => "That isn't a valid OpenSSH public key."),
        },
        None => None,
    };

    create!(DeviceAuthorization {
        device_code_hash: DeviceAuthorization::hash_code(&device_code),
        user_code_hash: DeviceAuthorization::hash_code(&DeviceAuthorization::normalize_code(&user_code)),
        device_name: name,
        status: DeviceStatus::Pending,
        public_key: ssh_key.as_ref().map(|key| key.public_key.clone()),
        fingerprint: ssh_key.as_ref().map(|key| key.fingerprint.clone()),
        key_label: ssh_key.as_ref().map(|key| key.label.clone()),
        expires_at: laravel::now().plus(10.minutes()).timestamp(),
    })
    .await?;

    let config = laravel::config();
    let verification_url = format!(
        "{}/activate/{}",
        config.app.url.trim_end_matches('/'),
        user_code_display
    );
    let ssh_key = ssh_key.map(|key| {
        json!({
            "fingerprint": key.fingerprint,
            "label": key.label,
        })
    });

    Ok(Response::new(Json(json!({
        "device_code": device_code,
        "user_code": user_code_display,
        "verification_url": verification_url,
        "expires_in": 600,
        "interval": POLL_INTERVAL,
        "ssh_key": ssh_key,
    }))))
}

#[laravel::input]
pub struct PollLogin {
    device_code: String,
}

pub async fn token(Json(input): Json<PollLogin>) -> laravel::Result<Response> {
    let Some(mut authorization) = DeviceAuthorization::find_by_device_code(&input.device_code).await? else {
        return Ok(Response::new((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "invalid_device_code" })),
        )));
    };

    if authorization.is_expired() && authorization.status == DeviceStatus::Pending {
        return Ok(Response::new((
            StatusCode::GONE,
            Json(json!({ "error": "expired_token" })),
        )));
    }

    match authorization.status {
        DeviceStatus::Pending => Ok(Response::new((
            StatusCode::ACCEPTED,
            Json(json!({ "status": "pending", "interval": POLL_INTERVAL })),
        ))),
        DeviceStatus::Denied => Ok(Response::new((
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "access_denied" })),
        ))),
        DeviceStatus::Consumed => Ok(Response::new((
            StatusCode::CONFLICT,
            Json(json!({ "error": "device_code_used" })),
        ))),
        DeviceStatus::Approved => {
            let user_id = authorization.user_id.or_abort(400)?;
            let user = User::find(user_id).await?.or_abort(404)?;

            let plaintext = AgentToken::generate();
            let agent_token = create!(AgentToken {
                name: &authorization.device_name,
                token_hash: AgentToken::hash(&plaintext),
                last_used_at: laravel::now(),
                user: &user,
            })
            .await?;

            update!(authorization {
                status: DeviceStatus::Consumed,
                consumed_at: laravel::now(),
            })
            .await?;

            Ok(Response::new(Json(json!({
                "token": plaintext,
                "token_type": "Bearer",
                "token_id": agent_token.id,
                "user": user_json(&user),
            }))))
        }
    }
}

fn user_json(user: &User) -> Value {
    json!({
        "id": user.id,
        "name": user.name,
        "email": user.email,
    })
}
