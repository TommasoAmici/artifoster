use laravel::auth::Auth;
use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::view::View;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;
use webauthn_rs::prelude::{
    CreationChallengeResponse, Passkey as WebauthnPasskey, PasskeyAuthentication, PasskeyRegistration,
    PublicKeyCredential, RegisterPublicKeyCredential, RequestChallengeResponse, Uuid,
};

use super::ensure_signups_open;
use crate::config::WebauthnSettings;
use crate::models::{Passkey, User};

/// Enough for a phone, a laptop and a backup key without letting one account
/// grow a credential list large enough to strain the login ceremony.
const MAX_PASSKEYS: u64 = 10;

/// Existing credentials were registered before discoverable credentials were
/// required. Keep a bounded fallback list so those accounts can still sign in.
const MAX_FALLBACK_PASSKEYS: usize = 200;

#[derive(Deserialize)]
struct StartRegistration {
    name: String,
}

#[derive(Deserialize, Serialize)]
struct PendingRegistration {
    handle: String,
    name: String,
}

pub async fn register_page() -> laravel::Result<View> {
    ensure_signups_open().await?;

    Ok(view("auth.register", data! {}))
}

pub async fn register_options(session: Session, request: Request) -> laravel::Result<Json<serde_json::Value>> {
    ensure_signups_open().await?;

    let input: StartRegistration = parse_json(&request)?;
    let name = input.name.trim();

    if name.is_empty() || name.chars().count() > 100 {
        laravel::abort!(422, "Choose a name between 1 and 100 characters.");
    }

    let Some(settings) = WebauthnSettings::load() else {
        laravel::abort!(500, "WebAuthn is not configured.");
    };
    let Some(webauthn) = settings.webauthn() else {
        laravel::abort!(500, "WebAuthn is not configured.");
    };

    let handle = laravel::str::uuid().to_string();
    let uuid = Uuid::parse_str(&handle)
        .map_err(|_| laravel::abort_with(StatusCode::INTERNAL_SERVER_ERROR, "Invalid user handle."))?;

    let (options, state) = webauthn
        .start_passkey_registration(uuid, &handle, name, None)
        .map_err(|error| laravel::abort_with(StatusCode::BAD_REQUEST, error.to_string()))?;
    let options = require_discoverable(options);

    session.put("webauthn.registration", &state);
    session.put(
        "webauthn.pending_registration",
        &PendingRegistration {
            handle,
            name: name.to_owned(),
        },
    );

    Ok(Json(options))
}

pub async fn register_verify(
    auth: Auth<User>,
    session: Session,
    request: Request,
) -> laravel::Result<Json<serde_json::Value>> {
    ensure_signups_open().await?;

    let Some(state) = session.pull::<PasskeyRegistration>("webauthn.registration") else {
        laravel::abort!(400, "Start the passkey registration again.");
    };
    let Some(pending) = session.pull::<PendingRegistration>("webauthn.pending_registration") else {
        laravel::abort!(400, "Start the passkey registration again.");
    };

    let credential: RegisterPublicKeyCredential = parse_json(&request)?;

    let Some(settings) = WebauthnSettings::load() else {
        laravel::abort!(500, "WebAuthn is not configured.");
    };
    let Some(webauthn) = settings.webauthn() else {
        laravel::abort!(500, "WebAuthn is not configured.");
    };

    let passkey = webauthn
        .finish_passkey_registration(&credential, &state)
        .map_err(|error| laravel::abort_with(StatusCode::BAD_REQUEST, error.to_string()))?;

    if Passkey::find_by_credential_id(passkey.cred_id()).await?.is_some() {
        laravel::abort!(409, "That passkey is already registered.");
    }

    let encoded = serde_json::to_string(&passkey)
        .map_err(|error| laravel::Error::new(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    // The user only exists once the ceremony succeeds, so an abandoned or
    // failed registration leaves no account behind.
    let user = db::transaction(async |_| {
        let user = create!(User {
            name: &pending.name,
            webauthn_user_handle: &pending.handle,
        })
        .await?;

        create!(Passkey {
            user_id: user.id,
            credential_id: passkey.cred_id().to_vec(),
            passkey: &encoded,
            label: "Passkey".to_owned(),
        })
        .await?;

        Ok(user)
    })
    .await?;

    auth.login(&user).remember(true).await?;

    Ok(Json(json!({ "ok": true })))
}

pub async fn login_options(session: Session) -> laravel::Result<Response> {
    let Some(settings) = WebauthnSettings::load() else {
        laravel::abort!(500, "WebAuthn is not configured.");
    };
    let Some(webauthn) = settings.webauthn() else {
        laravel::abort!(500, "WebAuthn is not configured.");
    };

    if !Passkey::query().exists().await? {
        return Ok(Response::new((
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "no_passkeys", "message": "No passkeys are registered yet." })),
        )));
    }

    // Discoverable credentials let the authenticator choose the account, so the
    // options never enumerate (or load) every passkey in the instance.
    let (options, state) = webauthn
        .start_passkey_authentication(&[])
        .map_err(|error| laravel::abort_with(StatusCode::BAD_REQUEST, error.to_string()))?;

    session.put("webauthn.authentication", &state);

    Ok(Response::new(Json::<RequestChallengeResponse>(options)))
}

/// Sign-in for passkeys created before registrations required discoverable
/// credentials. It is bounded and separately throttled; the default login path
/// never lists credentials.
pub async fn login_options_saved(session: Session) -> laravel::Result<Response> {
    let Some(settings) = WebauthnSettings::load() else {
        laravel::abort!(500, "WebAuthn is not configured.");
    };
    let Some(webauthn) = settings.webauthn() else {
        laravel::abort!(500, "WebAuthn is not configured.");
    };

    let rows = Passkey::query().get().await?;
    let passkeys = rows
        .iter()
        .take(MAX_FALLBACK_PASSKEYS)
        .filter_map(Passkey::webauthn)
        .collect::<Vec<_>>();

    if passkeys.is_empty() {
        return Ok(Response::new((
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "no_passkeys", "message": "No passkeys are registered yet." })),
        )));
    }

    let (options, state) = webauthn
        .start_passkey_authentication(&passkeys)
        .map_err(|error| laravel::abort_with(StatusCode::BAD_REQUEST, error.to_string()))?;

    session.put("webauthn.authentication", &state);

    Ok(Response::new(Json::<RequestChallengeResponse>(options)))
}

pub async fn login_verify(
    auth: Auth<User>,
    session: Session,
    request: Request,
) -> laravel::Result<Json<serde_json::Value>> {
    let Some(state) = session.pull::<PasskeyAuthentication>("webauthn.authentication") else {
        laravel::abort!(400, "Start the passkey login again.");
    };

    let credential: PublicKeyCredential = parse_json(&request)?;

    let Some(settings) = WebauthnSettings::load() else {
        laravel::abort!(500, "WebAuthn is not configured.");
    };
    let Some(webauthn) = settings.webauthn() else {
        laravel::abort!(500, "WebAuthn is not configured.");
    };

    let Some(mut stored) = Passkey::find_by_credential_id(credential.get_credential_id()).await? else {
        laravel::abort!(401, "That passkey isn't registered.");
    };

    let Some(mut passkey) = stored.webauthn() else {
        laravel::abort!(500, "The registered passkey could not be read.");
    };

    let state = authentication_with_credential(state, &passkey)?;
    let result = webauthn
        .finish_passkey_authentication(&credential, &state)
        .map_err(|error| laravel::abort_with(StatusCode::UNAUTHORIZED, error.to_string()))?;

    if passkey.update_credential(&result).is_none() {
        laravel::abort!(401, "That passkey doesn't match.");
    }

    let encoded = serde_json::to_string(&passkey)
        .map_err(|error| laravel::Error::new(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    update!(stored {
        passkey: encoded,
        last_used_at: laravel::now(),
    })
    .await?;

    let user = User::find(stored.user_id).await?.or_abort(404)?;
    auth.login(&user).remember(true).await?;

    Ok(Json(json!({ "ok": true })))
}

pub async fn add_options(
    Authenticated(mut user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Json<serde_json::Value>> {
    let Some(settings) = WebauthnSettings::load() else {
        laravel::abort!(500, "WebAuthn is not configured.");
    };
    let Some(webauthn) = settings.webauthn() else {
        laravel::abort!(500, "WebAuthn is not configured.");
    };

    ensure_under_passkey_cap(user.id).await?;

    let handle = match &user.webauthn_user_handle {
        Some(handle) => handle.clone(),
        None => {
            let handle = laravel::str::uuid().to_string();

            update!(user {
                webauthn_user_handle: &handle
            })
            .await?;

            handle
        }
    };

    let uuid = Uuid::parse_str(&handle)
        .map_err(|_| laravel::abort_with(StatusCode::INTERNAL_SERVER_ERROR, "Invalid user handle."))?;
    let existing = Passkey::query()
        .filter(Passkey::user_id.eq(user.id))
        .get()
        .await?
        .into_iter()
        .map(|passkey| passkey.credential_id)
        .collect::<Vec<_>>();

    let (options, state) = webauthn
        .start_passkey_registration(uuid, &handle, &user.name, Some(existing))
        .map_err(|error| laravel::abort_with(StatusCode::BAD_REQUEST, error.to_string()))?;
    let options = require_discoverable(options);

    session.put("webauthn.registration", &state);
    session.put("webauthn.user_id", user.id);

    Ok(Json(options))
}

pub async fn add_verify(
    Authenticated(user): Authenticated<User>,
    session: Session,
    request: Request,
) -> laravel::Result<Json<serde_json::Value>> {
    let Some(state) = session.pull::<PasskeyRegistration>("webauthn.registration") else {
        laravel::abort!(400, "Start adding the passkey again.");
    };
    let user_id = session.pull::<u64>("webauthn.user_id").or_abort(400)?;

    if user_id != user.id {
        laravel::abort!(403);
    }

    ensure_under_passkey_cap(user.id).await?;

    let credential: RegisterPublicKeyCredential = parse_json(&request)?;

    let Some(settings) = WebauthnSettings::load() else {
        laravel::abort!(500, "WebAuthn is not configured.");
    };
    let Some(webauthn) = settings.webauthn() else {
        laravel::abort!(500, "WebAuthn is not configured.");
    };

    let passkey = webauthn
        .finish_passkey_registration(&credential, &state)
        .map_err(|error| laravel::abort_with(StatusCode::BAD_REQUEST, error.to_string()))?;

    if Passkey::find_by_credential_id(passkey.cred_id()).await?.is_some() {
        laravel::abort!(409, "That passkey is already registered.");
    }

    let encoded = serde_json::to_string(&passkey)
        .map_err(|error| laravel::Error::new(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    create!(Passkey {
        user_id: user.id,
        credential_id: passkey.cred_id().to_vec(),
        passkey: encoded,
        label: "Passkey".to_owned(),
    })
    .await?;

    Ok(Json(json!({ "ok": true })))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, passkey: Passkey) -> laravel::Result<Redirect> {
    if passkey.user_id != user.id {
        laravel::abort!(404);
    }

    passkey.delete().await?;

    Ok(redirect!(crate::http::handlers::account::show).with("status", "Passkey removed."))
}

/// Ask the authenticator to store a discoverable credential so usernameless
/// login can find it. Older credentials predate this and use the saved path.
///
/// The webauthn-rs builder hardcodes `requireResidentKey(false)`, and its option
/// type is not re-exported, so adjust the serialized options instead.
fn require_discoverable(options: CreationChallengeResponse) -> serde_json::Value {
    let mut value = serde_json::to_value(options).unwrap_or_else(|_| json!({}));

    if let Some(selection) = value
        .get_mut("publicKey")
        .and_then(|key| key.get_mut("authenticatorSelection"))
        .and_then(serde_json::Value::as_object_mut)
    {
        selection.insert("residentKey".to_owned(), "preferred".into());
        selection.insert("requireResidentKey".to_owned(), false.into());
    }

    value
}

async fn ensure_under_passkey_cap(user_id: u64) -> laravel::Result<()> {
    let count = Passkey::query().filter(Passkey::user_id.eq(user_id)).count().await?;

    if count >= MAX_PASSKEYS {
        laravel::abort!(422, format!("You can add at most {MAX_PASSKEYS} passkeys."));
    }

    Ok(())
}

/// webauthn-rs starts a discoverable ceremony with no credentials in the state
/// and offers no setter on `PasskeyAuthentication`. Once the authenticator names
/// its credential, put that single credential back into the state so the
/// signature can be verified.
fn authentication_with_credential(
    state: PasskeyAuthentication,
    passkey: &WebauthnPasskey,
) -> laravel::Result<PasskeyAuthentication> {
    let mut state =
        serde_json::to_value(state).map_err(|error| laravel::Error::new(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let passkey =
        serde_json::to_value(passkey).map_err(|error| laravel::Error::new(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let credential = passkey.get("cred").cloned().or_abort(500)?;

    {
        let state = state.as_object_mut().or_abort(500)?;
        let authentication = state
            .get_mut("ast")
            .and_then(serde_json::Value::as_object_mut)
            .or_abort(500)?;
        authentication.insert("credentials".to_owned(), serde_json::Value::Array(vec![credential]));
    }

    serde_json::from_value(state).map_err(|error| laravel::Error::new(StatusCode::INTERNAL_SERVER_ERROR, error))
}

fn parse_json<T: DeserializeOwned>(request: &Request) -> laravel::Result<T> {
    let body = request.content().or_abort(400)?;

    serde_json::from_slice(body)
        .map_err(|error| laravel::abort_with(StatusCode::BAD_REQUEST, format!("Invalid JSON: {error}")))
}
