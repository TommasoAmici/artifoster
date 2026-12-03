use app::models::{Passkey, User};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::model::create;
use laravel::testing::prelude::*;
use url::Url;
use webauthn_authenticator_rs::WebauthnAuthenticator;
use webauthn_authenticator_rs::softpasskey::SoftPasskey;
use webauthn_rs::prelude::{CreationChallengeResponse, RequestChallengeResponse};

fn origin() -> Url {
    Url::parse("http://localhost:8000").expect("the test app uses localhost")
}

#[laravel::test]
async fn a_passkey_can_create_an_account_and_sign_in_again(app: Application) -> laravel::Result<()> {
    let mut authenticator = SoftPasskey::new(true);

    let options = app
        .post("/webauthn/register/options")
        .json(json!({ "name": "Passkey User" }))
        .await;

    options.assert_ok();

    let creation: CreationChallengeResponse = serde_json::from_value(options.json()).unwrap();
    let credential = authenticator
        .do_registration(origin(), creation)
        .expect("the soft passkey registers");

    let verified = app
        .post("/webauthn/register/verify")
        .with_cookies_from(&options)
        .json(serde_json::to_value(credential).unwrap())
        .await;

    verified.assert_ok();

    app.get("/dashboard")
        .with_cookies_from(&verified)
        .await
        .assert_ok()
        .assert_see("Artifacts");

    app.assert_database_count("users", 1).await;
    app.assert_database_count("passkeys", 1).await;

    let options = app.post("/webauthn/login/options").await;
    options
        .assert_ok()
        .assert_json_path("publicKey.allowCredentials", json!([]));

    let request = discoverable_request(&options.json()).await;
    let credential = authenticator
        .do_authentication(origin(), request)
        .expect("the soft passkey authenticates");

    let logged_in = app
        .post("/webauthn/login/verify")
        .with_cookies_from(&options)
        .json(serde_json::to_value(credential).unwrap())
        .await;

    logged_in.assert_ok();

    app.get("/dashboard").with_cookies_from(&logged_in).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn saved_passkeys_can_still_sign_in(app: Application) -> laravel::Result<()> {
    let mut authenticator = SoftPasskey::new(true);

    let options = app
        .post("/webauthn/register/options")
        .json(json!({ "name": "Legacy Passkey" }))
        .await;
    let creation: CreationChallengeResponse = serde_json::from_value(options.json()).unwrap();
    let credential = authenticator
        .do_registration(origin(), creation)
        .expect("the soft passkey registers");

    app.post("/webauthn/register/verify")
        .with_cookies_from(&options)
        .json(serde_json::to_value(credential).unwrap())
        .await
        .assert_ok();

    let options = app.post("/webauthn/login/options/saved").await;
    options.assert_ok();

    let payload = options.json();
    let listed = payload["publicKey"]["allowCredentials"]
        .as_array()
        .is_some_and(|credentials| !credentials.is_empty());
    assert!(listed, "the saved fallback lists existing credentials");

    let request: RequestChallengeResponse = serde_json::from_value(payload).unwrap();
    let credential = authenticator
        .do_authentication(origin(), request)
        .expect("the soft passkey authenticates");

    app.post("/webauthn/login/verify")
        .with_cookies_from(&options)
        .json(serde_json::to_value(credential).unwrap())
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_signed_in_user_can_add_another_passkey(app: Application) -> laravel::Result<()> {
    let mut first = SoftPasskey::new(true);
    let options = app
        .post("/webauthn/register/options")
        .json(json!({ "name": "Two Passkeys" }))
        .await;
    let creation: CreationChallengeResponse = serde_json::from_value(options.json()).unwrap();
    let credential = first
        .do_registration(origin(), creation)
        .expect("the first passkey registers");

    let verified = app
        .post("/webauthn/register/verify")
        .with_cookies_from(&options)
        .json(serde_json::to_value(credential).unwrap())
        .await;
    verified.assert_ok();

    let mut second = SoftPasskey::new(true);
    let options = app
        .post("/webauthn/passkeys/options")
        .with_cookies_from(&verified)
        .await;
    options.assert_ok();

    let creation: CreationChallengeResponse = serde_json::from_value(options.json()).unwrap();
    let credential = second
        .do_registration(origin(), creation)
        .expect("the second passkey registers");

    let added = app
        .post("/webauthn/passkeys/verify")
        .with_cookies_from(&options)
        .json(serde_json::to_value(credential).unwrap())
        .await;
    added.assert_ok();

    app.assert_database_count("passkeys", 2).await;
    app.assert_database_count("users", 1).await;

    app.get("/account")
        .with_cookies_from(&verified)
        .await
        .assert_ok()
        .assert_see("Passkeys");

    Ok(())
}

#[laravel::test]
async fn a_registration_challenge_cannot_be_replayed(app: Application) {
    let mut authenticator = SoftPasskey::new(true);

    let options = app
        .post("/webauthn/register/options")
        .json(json!({ "name": "Passkey User" }))
        .await;

    let creation: CreationChallengeResponse = serde_json::from_value(options.json()).unwrap();
    let credential = authenticator
        .do_registration(origin(), creation)
        .expect("the soft passkey registers");
    let payload = serde_json::to_value(credential).unwrap();

    app.post("/webauthn/register/verify")
        .with_cookies_from(&options)
        .json(payload.clone())
        .await
        .assert_ok();

    app.post("/webauthn/register/verify")
        .with_cookies_from(&options)
        .json(payload)
        .await
        .assert_bad_request();
}

#[laravel::test]
async fn register_options_alone_creates_no_user(app: Application) {
    app.post("/webauthn/register/options")
        .json(json!({ "name": "Abandoned Ceremony" }))
        .await
        .assert_ok();

    app.assert_database_count("users", 0).await;
}

#[laravel::test]
async fn login_options_report_when_no_passkeys_exist(app: Application) {
    app.post("/webauthn/login/options")
        .await
        .assert_not_found()
        .assert_json_path("error", "no_passkeys");
}

#[laravel::test]
async fn a_user_cannot_register_more_than_the_passkey_limit(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for index in 0..10u8 {
        create!(Passkey {
            user_id: user.id,
            credential_id: vec![index; 16],
            passkey: "{}".to_owned(),
            label: format!("Key {index}"),
        })
        .await?;
    }

    app.post("/webauthn/passkeys/options")
        .acting_as(&user)
        .await
        .assert_status(422);

    Ok(())
}

/// SoftPasskey cannot discover credentials on its own, so hand it the one a
/// real authenticator would have found while the server still sends an empty
/// allowCredentials list.
async fn discoverable_request(options: &serde_json::Value) -> RequestChallengeResponse {
    let stored = Passkey::query()
        .first()
        .await
        .expect("the passkey query succeeds")
        .expect("a passkey is stored");
    let mut options = options.clone();

    options["publicKey"]["allowCredentials"] = json!([{
        "type": "public-key",
        "id": URL_SAFE_NO_PAD.encode(&stored.credential_id),
    }]);

    serde_json::from_value(options).expect("the options decode")
}

#[laravel::test]
async fn the_login_page_offers_passkeys(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_see("passkey")
        .assert_see("SSH key");

    app.get("/register")
        .await
        .assert_ok()
        .assert_view_is("auth.register")
        .assert_see("Create with a passkey");
}

fn closed_signups() -> Application {
    app::testing::configure()
        .with_envs([("SIGNUPS_ENABLED", "false")])
        .create()
}

#[laravel::test(app = closed_signups)]
async fn the_first_passkey_can_create_the_only_account_when_signups_are_closed(
    app: Application,
) -> laravel::Result<()> {
    app.get("/login")
        .await
        .assert_ok()
        .assert_see("Create an account with a passkey");
    app.get("/register").await.assert_ok();

    let mut authenticator = SoftPasskey::new(true);
    let options = app
        .post("/webauthn/register/options")
        .json(json!({ "name": "First User" }))
        .await;
    options.assert_ok();

    let creation: CreationChallengeResponse = serde_json::from_value(options.json()).unwrap();
    let credential = authenticator
        .do_registration(origin(), creation)
        .expect("the soft passkey registers");

    let verified = app
        .post("/webauthn/register/verify")
        .with_cookies_from(&options)
        .json(serde_json::to_value(credential).unwrap())
        .await;
    verified.assert_ok();

    app.get("/dashboard").with_cookies_from(&verified).await.assert_ok();
    app.assert_database_count("users", 1).await;

    app.get("/register").await.assert_forbidden();
    app.post("/webauthn/register/options")
        .json(json!({ "name": "Second User" }))
        .await
        .assert_forbidden();
    app.get("/login")
        .await
        .assert_ok()
        .assert_see("Sign-ups are closed.")
        .assert_dont_see("Create an account with a passkey");

    Ok(())
}
