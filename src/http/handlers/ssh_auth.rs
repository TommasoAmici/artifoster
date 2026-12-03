use laravel::db::{self, col, values};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::ToSpan;
use laravel::validation::invalid;
use serde_json::{Value, json};

use super::ensure_signups_open;
use crate::models::{AgentToken, LoginLink, SshChallenge, SshChallengeKind, SshKey, SshLinkCode, User};
use crate::support::ssh::{LINK_NAMESPACE, LOGIN_NAMESPACE, parse_public_key, verify};

#[laravel::input]
pub struct StartRequest {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(required)]
    public_key: String,
    #[serde(default)]
    link_code: Option<String>,
}

#[laravel::input]
pub struct VerifyRequest {
    #[validate(required)]
    challenge: String,
    #[validate(required)]
    signature: String,
}

pub async fn start(Json(input): Json<StartRequest>) -> laravel::Result<Response> {
    let Some(key) = parse_public_key(&input.public_key) else {
        invalid!(public_key => "That isn't a valid OpenSSH public key.");
    };

    let existing = SshKey::first_where(SshKey::fingerprint.eq(&key.fingerprint)).await?;

    let (kind, user_id, namespace, lifetime, expires_in) = match input.link_code.as_deref() {
        Some(code) => {
            let Some(mut link) = SshLinkCode::find_by_code(code).await? else {
                invalid!(link_code => "That link code doesn't exist.");
            };

            if link.is_expired() || link.is_consumed() {
                invalid!(link_code => "That link code has expired. Create a new one.");
            }

            if let Some(existing) = &existing {
                if existing.user_id != link.user_id {
                    laravel::abort!(409, "That SSH key already belongs to another account.");
                }

                if existing.is_active() {
                    laravel::abort!(409, "That SSH key is already linked to this account.");
                }
            }

            update!(link {
                consumed_at: laravel::now()
            })
            .await?;

            (
                SshChallengeKind::Link,
                Some(link.user_id),
                LINK_NAMESPACE,
                10.minutes(),
                600,
            )
        }
        None => match &existing {
            Some(key) if key.is_active() => (
                SshChallengeKind::Login,
                Some(key.user_id),
                LOGIN_NAMESPACE,
                5.minutes(),
                300,
            ),
            Some(_) => laravel::abort!(403, "That SSH key has been revoked."),
            None => {
                ensure_signups_open().await?;

                (SshChallengeKind::Enroll, None, LOGIN_NAMESPACE, 10.minutes(), 600)
            }
        },
    };

    let nonce = laravel::str::random(64);
    let challenge = format!("{namespace}|{nonce}");
    let expires_at = laravel::now().plus(lifetime).timestamp();

    create!(SshChallenge {
        kind,
        challenge_hash: SshChallenge::hash(&challenge),
        public_key: &key.public_key,
        fingerprint: &key.fingerprint,
        key_label: &key.label,
        device_name: input.name.trim(),
        user_id,
        expires_at,
    })
    .await?;

    Ok(Response::new(Json(json!({
        "challenge": challenge,
        "namespace": namespace,
        "expires_in": expires_in,
    }))))
}

pub async fn login(Json(input): Json<VerifyRequest>) -> laravel::Result<Response> {
    let Some(mut challenge) = SshChallenge::find_by_challenge(&input.challenge).await? else {
        invalid!(challenge => "That challenge doesn't exist. Start the login again.");
    };

    if !matches!(challenge.kind, SshChallengeKind::Login | SshChallengeKind::Enroll)
        || challenge.is_expired()
        || challenge.is_consumed()
        || challenge.is_locked()
    {
        laravel::abort!(409, "That challenge has expired. Start the login again.");
    }

    if !verify(
        &challenge.public_key,
        LOGIN_NAMESPACE,
        &input.challenge,
        &input.signature,
    ) {
        update!(challenge {
            attempts: challenge.attempts + 1
        })
        .await?;

        return Ok(Response::new((
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "invalid_signature" })),
        )));
    }

    if !claim_challenge(&challenge).await? {
        laravel::abort!(409, "That challenge has expired. Start the login again.");
    }

    let mut key = match SshKey::find_active(&challenge.fingerprint).await? {
        Some(key) => key,
        None if challenge.kind == SshChallengeKind::Enroll => {
            ensure_signups_open().await?;

            let user = create!(User {
                name: &challenge.key_label,
            })
            .await?;

            create!(SshKey {
                fingerprint: &challenge.fingerprint,
                public_key: &challenge.public_key,
                label: &challenge.key_label,
                user: &user,
            })
            .await?
        }
        None => laravel::abort!(403, "This SSH key is no longer linked to an account."),
    };

    let user = User::find(key.user_id).await?.or_abort(404)?;

    let login_token = LoginLink::generate();
    let login_link = create!(LoginLink {
        token_hash: LoginLink::hash(&login_token),
        expires_at: laravel::now().plus(10.minutes()).timestamp(),
        user: &user,
    })
    .await?;

    let plaintext = AgentToken::generate();
    let agent_token = create!(AgentToken {
        name: format!("SSH: {}", key.label),
        token_hash: AgentToken::hash(&plaintext),
        last_used_at: laravel::now(),
        expires_at: laravel::now().plus(90.days()).timestamp(),
        user: &user,
    })
    .await?;

    update!(key {
        last_used_at: laravel::now()
    })
    .await?;

    Ok(Response::new(Json(json!({
        "token": plaintext,
        "token_type": "Bearer",
        "token_id": agent_token.id,
        "user": user_json(&user),
        "browser_url": login_url(&login_token),
        "login_link_expires_in": 600,
        "login_link_id": login_link.id,
    }))))
}

pub async fn link(Json(input): Json<VerifyRequest>) -> laravel::Result<Response> {
    let Some(mut challenge) = SshChallenge::find_by_challenge(&input.challenge).await? else {
        invalid!(challenge => "That challenge doesn't exist. Create a new link code.");
    };

    if challenge.kind != SshChallengeKind::Link
        || challenge.is_expired()
        || challenge.is_consumed()
        || challenge.is_locked()
    {
        laravel::abort!(409, "That challenge has expired. Create a new link code.");
    }

    if !verify(
        &challenge.public_key,
        LINK_NAMESPACE,
        &input.challenge,
        &input.signature,
    ) {
        update!(challenge {
            attempts: challenge.attempts + 1
        })
        .await?;

        return Ok(Response::new((
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "invalid_signature" })),
        )));
    }

    if !claim_challenge(&challenge).await? {
        laravel::abort!(409, "That challenge has expired. Create a new link code.");
    }

    let user_id = challenge.user_id.or_abort(400)?;

    if let Some(existing) = SshKey::first_where(SshKey::fingerprint.eq(&challenge.fingerprint)).await?
        && existing.user_id != user_id
    {
        laravel::abort!(409, "That SSH key already belongs to another account.");
    }

    let Some(key) = parse_public_key(&challenge.public_key) else {
        laravel::abort!(400, "The stored SSH key is no longer valid.");
    };

    let ssh_key = match SshKey::first_where(SshKey::fingerprint.eq(&key.fingerprint)).await? {
        Some(mut existing) => {
            update!(existing {
                public_key: &key.public_key,
                label: &challenge.key_label,
                revoked_at: None,
            })
            .await?;

            existing
        }
        None => {
            create!(SshKey {
                fingerprint: &key.fingerprint,
                public_key: &key.public_key,
                label: &challenge.key_label,
                user_id,
            })
            .await?
        }
    };

    Ok(Response::new(Json(json!({
        "id": ssh_key.id,
        "fingerprint": ssh_key.fingerprint,
        "label": ssh_key.label,
        "created_at": ssh_key.created_at,
    }))))
}

/// Atomically marks an unused challenge as consumed so two concurrent verifies
/// cannot both mint an agent token from the same signature.
async fn claim_challenge(challenge: &SshChallenge) -> laravel::Result<bool> {
    let now = laravel::now().timestamp();
    let claimed = db::table("ssh_challenges")
        .filter(col("id").eq(challenge.id))
        .filter(col("consumed_at").is_null())
        .update(values! {
            consumed_at: now,
            updated_at: now,
        })
        .await?;

    Ok(claimed > 0)
}

fn login_url(token: &str) -> String {
    format!(
        "{}/login/link/{}",
        laravel::config().app.url.trim_end_matches('/'),
        token
    )
}

fn user_json(user: &User) -> Value {
    json!({
        "id": user.id,
        "name": user.name,
        "email": user.email,
    })
}
