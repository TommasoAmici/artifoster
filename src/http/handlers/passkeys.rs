use laravel::auth::Auth;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::view::View;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;
use webauthn_rs::prelude::{
    CreationChallengeResponse, PasskeyAuthentication, PasskeyRegistration, PublicKeyCredential,
    RegisterPublicKeyCredential, RequestChallengeResponse, Uuid,
};

use crate::config::WebauthnSettings;
use crate::models::{Passkey, User};

#[derive(Deserialize)]
struct StartRegistration {
    name: String,
}

pub async fn register_page() -> View {
    view("auth.register", data! {})
}

pub async fn register_options(session: Session, request: Request) -> laravel::Result<Json<CreationChallengeResponse>> {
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
    let user = create!(User {
        name,
        webauthn_user_handle: &handle,
    })
    .await?;

    let uuid = Uuid::parse_str(&handle)
        .map_err(|_| laravel::abort_with(StatusCode::INTERNAL_SERVER_ERROR, "Invalid user handle."))?;

    let (options, state) = match webauthn.start_passkey_registration(uuid, &handle, name, None) {
        Ok(result) => result,
        Err(error) => {
            user.delete().await?;

            return Err(laravel::abort_with(StatusCode::BAD_REQUEST, error.to_string()));
        }
    };

    session.put("webauthn.registration", &state);
    session.put("webauthn.user_id", user.id);
    session.put("webauthn.new_user", true);

    Ok(Json(options))
}

pub async fn register_verify(
    auth: Auth<User>,
    session: Session,
    request: Request,
) -> laravel::Result<Json<serde_json::Value>> {
    let Some(state) = session.pull::<PasskeyRegistration>("webauthn.registration") else {
        laravel::abort!(400, "Start the passkey registration again.");
    };
    let user_id = session.pull::<u64>("webauthn.user_id").or_abort(400)?;
    let new_user = session.pull::<bool>("webauthn.new_user").unwrap_or(false);

    let credential: RegisterPublicKeyCredential = parse_json(&request)?;

    let Some(settings) = WebauthnSettings::load() else {
        laravel::abort!(500, "WebAuthn is not configured.");
    };
    let Some(webauthn) = settings.webauthn() else {
        laravel::abort!(500, "WebAuthn is not configured.");
    };

    let passkey = match webauthn.finish_passkey_registration(&credential, &state) {
        Ok(passkey) => passkey,
        Err(error) => {
            if new_user && let Some(user) = User::find(user_id).await? {
                user.delete().await?;
            }

            return Err(laravel::abort_with(StatusCode::BAD_REQUEST, error.to_string()));
        }
    };

    if Passkey::find_by_credential_id(passkey.cred_id()).await?.is_some() {
        laravel::abort!(409, "That passkey is already registered.");
    }

    let encoded = serde_json::to_string(&passkey)
        .map_err(|error| laravel::Error::new(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    create!(Passkey {
        user_id,
        credential_id: passkey.cred_id().to_vec(),
        passkey: encoded,
        label: "Passkey".to_owned(),
    })
    .await?;

    let user = User::find(user_id).await?.or_abort(404)?;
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

    let rows = Passkey::query().get().await?;
    let passkeys = rows.iter().filter_map(Passkey::webauthn).collect::<Vec<_>>();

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

    let result = webauthn
        .finish_passkey_authentication(&credential, &state)
        .map_err(|error| laravel::abort_with(StatusCode::UNAUTHORIZED, error.to_string()))?;

    let Some(mut stored) = Passkey::find_by_credential_id(result.cred_id()).await? else {
        laravel::abort!(401, "That passkey isn't registered.");
    };

    let Some(mut passkey) = stored.webauthn() else {
        laravel::abort!(500, "The registered passkey could not be read.");
    };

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
) -> laravel::Result<Json<CreationChallengeResponse>> {
    let Some(settings) = WebauthnSettings::load() else {
        laravel::abort!(500, "WebAuthn is not configured.");
    };
    let Some(webauthn) = settings.webauthn() else {
        laravel::abort!(500, "WebAuthn is not configured.");
    };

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

    session.put("webauthn.registration", &state);
    session.put("webauthn.user_id", user.id);
    session.put("webauthn.new_user", false);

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

fn parse_json<T: DeserializeOwned>(request: &Request) -> laravel::Result<T> {
    let body = request.content().or_abort(400)?;

    serde_json::from_slice(body)
        .map_err(|error| laravel::abort_with(StatusCode::BAD_REQUEST, format!("Invalid JSON: {error}")))
}
