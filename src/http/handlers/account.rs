use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::ToSpan;
use laravel::validation::invalid;
use laravel::view::View;
use serde::Serialize;

use crate::models::{Passkey, SshKey, SshLinkCode, User};

#[derive(Serialize)]
struct PasskeyRow {
    id: u64,
    label: String,
    created_at: String,
    last_used_at: Option<String>,
}

#[derive(Serialize)]
struct SshKeyRow {
    id: u64,
    label: String,
    fingerprint: String,
    created_at: String,
    last_used_at: Option<String>,
    revoked: bool,
}

#[laravel::input(fills = User)]
#[validate(authenticated)]
pub struct EditAccount {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(email, max_length(255))]
    email: Option<String>,
}

pub async fn show(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<View> {
    let passkeys = Passkey::query()
        .filter(Passkey::user_id.eq(user.id))
        .order_by(Passkey::created_at.desc())
        .get()
        .await?;

    let ssh_keys = SshKey::query()
        .filter(SshKey::user_id.eq(user.id))
        .order_by(SshKey::created_at.desc())
        .get()
        .await?;

    let ssh_link_code = session.pull::<String>("ssh_link_code");

    Ok(view(
        "account",
        data! {
            user,
            passkeys => passkeys.iter().map(passkey_row).collect::<Vec<_>>(),
            ssh_keys => ssh_keys.iter().map(key_row).collect::<Vec<_>>(),
            ssh_link_code,
        },
    ))
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(input): Valid<EditAccount>,
) -> laravel::Result<Redirect> {
    if let Some(email) = input.email.as_deref() {
        let taken = User::query()
            .filter(User::email.eq(email))
            .filter(User::id.ne(user.id))
            .exists()
            .await?;

        if taken {
            invalid!(email => "That email is already in use.");
        }
    }

    update!(user { ..input }).await?;

    Ok(redirect!(show).with("status", "Account updated."))
}

pub async fn create_ssh_link_code(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let code = SshLinkCode::generate();

    create!(SshLinkCode {
        user_id: user.id,
        code_hash: SshLinkCode::hash(&code),
        expires_at: laravel::now().plus(10.minutes()).timestamp(),
    })
    .await?;

    Ok(redirect!(show).with("ssh_link_code", SshLinkCode::format(&code)))
}

fn passkey_row(passkey: &Passkey) -> PasskeyRow {
    PasskeyRow {
        id: passkey.id,
        label: passkey.label.clone(),
        created_at: passkey.created_at.to_string(),
        last_used_at: passkey.last_used_at.as_ref().map(ToString::to_string),
    }
}

fn key_row(key: &SshKey) -> SshKeyRow {
    SshKeyRow {
        id: key.id,
        label: key.label.clone(),
        fingerprint: key.fingerprint.clone(),
        created_at: key.created_at.to_string(),
        last_used_at: key.last_used_at.as_ref().map(ToString::to_string),
        revoked: !key.is_active(),
    }
}
