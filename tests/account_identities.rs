use app::models::{Passkey, SshLinkCode, User};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use ssh_key::{HashAlg, LineEnding, PrivateKey, PublicKey};
use url::Url;
use webauthn_authenticator_rs::WebauthnAuthenticator;
use webauthn_authenticator_rs::softpasskey::SoftPasskey;
use webauthn_rs::prelude::{CreationChallengeResponse, RequestChallengeResponse};

const PRIVATE_KEY: &str = include_str!("fixtures/ssh_login_test");
const PUBLIC_KEY: &str = include_str!("fixtures/ssh_login_test.pub");

fn origin() -> Url {
    Url::parse("http://localhost:8000").expect("the test app uses localhost")
}

/// SoftPasskey does not implement resident credentials. The server still
/// requires them; downgrade only the test client's copy of the options.
fn soft_creation(options: &serde_json::Value) -> CreationChallengeResponse {
    let mut value = options.clone();
    value["publicKey"]["authenticatorSelection"]["residentKey"] = json!("preferred");
    value["publicKey"]["authenticatorSelection"]["requireResidentKey"] = json!(false);

    serde_json::from_value(value).expect("the creation options decode")
}

fn public_key() -> String {
    PublicKey::from_openssh(PUBLIC_KEY)
        .expect("the fixture is a public key")
        .to_openssh()
        .expect("the key encodes")
}

fn sign(namespace: &str, challenge: &str) -> String {
    let key = PrivateKey::from_openssh(PRIVATE_KEY).expect("the fixture is a private key");

    key.sign(namespace, HashAlg::Sha512, challenge.as_bytes())
        .expect("the key signs")
        .to_pem(LineEnding::LF)
        .expect("the signature encodes")
}

#[laravel::test]
async fn a_passkey_and_an_ssh_key_open_the_same_account(app: Application) -> laravel::Result<()> {
    let mut authenticator = SoftPasskey::new(true);

    let options = app
        .post("/webauthn/register/options")
        .json(json!({ "name": "Same Account" }))
        .await;
    let creation = soft_creation(&options.json());
    let credential = authenticator
        .do_registration(origin(), creation)
        .expect("the passkey registers");

    app.post("/webauthn/register/verify")
        .with_cookies_from(&options)
        .json(serde_json::to_value(credential).unwrap())
        .await
        .assert_ok();

    let user = User::query().first().await?.expect("the passkey created a user");
    let code = "LINKCODE";
    let code = format!("{}-{}", &code[..4], &code[4..]);

    create!(SshLinkCode {
        user_id: user.id,
        code_hash: SshLinkCode::hash(&code),
        expires_at: laravel::now().plus(10.minutes()).timestamp(),
    })
    .await?;

    let started = app
        .post("/api/ssh/challenges")
        .json(json!({
            "name": "Link this key",
            "public_key": public_key(),
            "link_code": code,
        }))
        .await;
    let challenge = started.json()["challenge"].as_str().unwrap().to_owned();
    let signature = sign("artifoster-key-link@v1", &challenge);

    app.post("/api/ssh/keys/link")
        .json(json!({ "challenge": challenge, "signature": signature }))
        .await
        .assert_ok();

    let started = app
        .post("/api/ssh/challenges")
        .json(json!({ "name": "SSH login", "public_key": public_key() }))
        .await;
    let challenge = started.json()["challenge"].as_str().unwrap().to_owned();
    let signature = sign("artifoster-login@v1", &challenge);

    app.post("/api/ssh/login")
        .json(json!({ "challenge": challenge, "signature": signature }))
        .await
        .assert_ok()
        .assert_json_path("user.id", user.id);

    let options = app.post("/webauthn/login/options").await;
    let request = discoverable_request(&options.json()).await;
    let credential = authenticator
        .do_authentication(origin(), request)
        .expect("the passkey authenticates");

    app.post("/webauthn/login/verify")
        .with_cookies_from(&options)
        .json(serde_json::to_value(credential).unwrap())
        .await
        .assert_ok();

    app.assert_database_count("users", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_duplicate_email_is_rejected_without_a_server_error(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;
    let email = other.email.clone().expect("the factory sets an email");

    app.put("/account")
        .acting_as(&user)
        .json(json!({ "name": "Renamed", "email": email }))
        .await
        .assert_status(422)
        .assert_json_path("errors.email.0", "That email is already in use.");

    let stored = User::find(user.id).await?.expect("the user still exists");

    assert_eq!(stored.email, user.email);

    Ok(())
}

/// A discoverable authenticator knows its credential; SoftPasskey needs to be
/// told which one to use even though the server sends no credential list.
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
