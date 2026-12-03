use app::models::{SshKey, SshLinkCode, User};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use ssh_key::{HashAlg, LineEnding, PrivateKey, PublicKey};

const PRIVATE_KEY: &str = include_str!("fixtures/ssh_login_test");
const PUBLIC_KEY: &str = include_str!("fixtures/ssh_login_test.pub");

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

fn closed_signups() -> Application {
    app::testing::configure()
        .with_envs([("SIGNUPS_ENABLED", "false")])
        .create()
}

async fn link_key(user: &User) -> laravel::Result<()> {
    let key = PublicKey::from_openssh(&public_key()).expect("valid key");

    create!(SshKey {
        user_id: user.id,
        fingerprint: key.fingerprint(HashAlg::Sha256).to_string(),
        public_key: key.to_openssh().expect("encodes"),
        label: "Test key".to_owned(),
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn an_ssh_key_can_sign_in_and_open_a_browser_session(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    link_key(&user).await?;

    let started = app
        .post("/api/ssh/challenges")
        .json(json!({ "name": "Claude Code", "public_key": public_key() }))
        .await;

    started.assert_ok().assert_json_path("namespace", "artifoster-login@v1");

    let challenge = started.json()["challenge"].as_str().unwrap().to_owned();
    let signature = sign("artifoster-login@v1", &challenge);

    let verified = app
        .post("/api/ssh/login")
        .json(json!({ "challenge": challenge, "signature": signature }))
        .await;

    verified
        .assert_ok()
        .assert_json_path("token_type", "Bearer")
        .assert_json_path("user.id", user.id);

    let token = verified.json()["token"].as_str().unwrap().to_owned();
    let browser_url = verified.json()["browser_url"].as_str().unwrap().to_owned();

    app.get("/api/artifacts").token(&token).await.assert_ok();

    let path = browser_url
        .strip_prefix("http://localhost:8000")
        .expect("the browser URL uses APP_URL");

    let confirmation = app.get(path).await;
    confirmation.assert_ok().assert_see("Sign in as").assert_see(&user.name);

    let login = app.post(path).await;
    login.assert_redirect_to("/dashboard");

    app.get("/dashboard")
        .with_cookies_from(&login)
        .await
        .assert_ok()
        .assert_see("Artifacts");

    Ok(())
}

#[laravel::test]
async fn a_get_confirms_but_does_not_consume_a_login_link(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    link_key(&user).await?;

    let started = app
        .post("/api/ssh/challenges")
        .json(json!({ "name": "Claude Code", "public_key": public_key() }))
        .await;

    let challenge = started.json()["challenge"].as_str().unwrap().to_owned();
    let signature = sign("artifoster-login@v1", &challenge);

    let verified = app
        .post("/api/ssh/login")
        .json(json!({ "challenge": challenge, "signature": signature }))
        .await;

    let browser_url = verified.json()["browser_url"].as_str().unwrap().to_owned();
    let path = browser_url
        .strip_prefix("http://localhost:8000")
        .expect("the browser URL uses APP_URL");

    let confirmation = app.get(path).await;
    confirmation.assert_ok().assert_see("Sign in as");

    app.get(path).await.assert_ok().assert_see("Sign in as");

    app.post(path).await.assert_redirect_to("/dashboard");
    app.post(path).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_login_challenge_cannot_be_used_twice(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    link_key(&user).await?;

    let started = app
        .post("/api/ssh/challenges")
        .json(json!({ "name": "Claude Code", "public_key": public_key() }))
        .await;

    let challenge = started.json()["challenge"].as_str().unwrap().to_owned();
    let signature = sign("artifoster-login@v1", &challenge);
    let body = json!({ "challenge": challenge, "signature": signature });

    app.post("/api/ssh/login").json(body.clone()).await.assert_ok();
    app.post("/api/ssh/login").json(body).await.assert_status(409);

    Ok(())
}

#[laravel::test]
async fn a_wrong_namespace_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    link_key(&user).await?;

    let started = app
        .post("/api/ssh/challenges")
        .json(json!({ "name": "Claude Code", "public_key": public_key() }))
        .await;

    let challenge = started.json()["challenge"].as_str().unwrap().to_owned();
    let signature = sign("artifoster-key-link@v1", &challenge);

    app.post("/api/ssh/login")
        .json(json!({ "challenge": challenge, "signature": signature }))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn a_new_ssh_key_can_create_an_account(app: Application) -> laravel::Result<()> {
    let started = app
        .post("/api/ssh/challenges")
        .json(json!({ "name": "First login", "public_key": public_key() }))
        .await;

    started.assert_ok();

    let challenge = started.json()["challenge"].as_str().unwrap().to_owned();
    let signature = sign("artifoster-login@v1", &challenge);

    app.post("/api/ssh/login")
        .json(json!({ "challenge": challenge, "signature": signature }))
        .await
        .assert_ok()
        .assert_json_path("token_type", "Bearer");

    app.assert_database_count("users", 1).await;
    app.assert_database_count("ssh_keys", 1).await;

    Ok(())
}

#[laravel::test(app = closed_signups)]
async fn the_first_ssh_key_can_create_the_only_account_when_signups_are_closed(
    app: Application,
) -> laravel::Result<()> {
    let started = app
        .post("/api/ssh/challenges")
        .json(json!({ "name": "First login", "public_key": public_key() }))
        .await;
    started.assert_ok();

    let challenge = started.json()["challenge"].as_str().unwrap().to_owned();
    let signature = sign("artifoster-login@v1", &challenge);

    app.post("/api/ssh/login")
        .json(json!({ "challenge": challenge, "signature": signature }))
        .await
        .assert_ok()
        .assert_json_path("token_type", "Bearer");

    app.assert_database_count("users", 1).await;
    app.assert_database_count("ssh_keys", 1).await;

    Ok(())
}

#[laravel::test(app = closed_signups)]
async fn a_new_ssh_key_cannot_create_a_second_account_when_signups_are_closed(app: Application) -> laravel::Result<()> {
    User::factory().create().await?;

    app.post("/api/ssh/challenges")
        .json(json!({ "name": "Second login", "public_key": public_key() }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test(app = closed_signups)]
async fn an_existing_ssh_key_still_signs_in_when_signups_are_closed(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    link_key(&user).await?;

    let started = app
        .post("/api/ssh/challenges")
        .json(json!({ "name": "Claude Code", "public_key": public_key() }))
        .await;
    started.assert_ok();

    let challenge = started.json()["challenge"].as_str().unwrap().to_owned();
    let signature = sign("artifoster-login@v1", &challenge);

    app.post("/api/ssh/login")
        .json(json!({ "challenge": challenge, "signature": signature }))
        .await
        .assert_ok()
        .assert_json_path("user.id", user.id);

    Ok(())
}

#[laravel::test]
async fn a_link_code_adds_a_key_to_the_signed_in_account(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let code = "TESTCODE";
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
            "name": "New key",
            "public_key": public_key(),
            "link_code": code,
        }))
        .await;

    started
        .assert_ok()
        .assert_json_path("namespace", "artifoster-key-link@v1");

    let challenge = started.json()["challenge"].as_str().unwrap().to_owned();
    let signature = sign("artifoster-key-link@v1", &challenge);

    app.post("/api/ssh/keys/link")
        .json(json!({ "challenge": challenge, "signature": signature }))
        .await
        .assert_ok()
        .assert_json_path("label", "test key");

    app.assert_database_has("ssh_keys", json!({ "user_id": user.id })).await;

    Ok(())
}

#[laravel::test]
async fn a_revoked_key_cannot_sign_in(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    link_key(&user).await?;

    let Some(mut key) = SshKey::first_where(SshKey::user_id.eq(user.id)).await? else {
        panic!("the key was created");
    };

    update!(key {
        revoked_at: laravel::now()
    })
    .await?;

    app.post("/api/ssh/challenges")
        .json(json!({ "name": "Revoked", "public_key": public_key() }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn the_account_page_lists_ssh_keys(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    link_key(&user).await?;

    app.get("/account")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("Test key")
        .assert_see("SSH keys");

    Ok(())
}
