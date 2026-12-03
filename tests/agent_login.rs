use app::models::{SshKey, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use ssh_key::{HashAlg, PublicKey};

const PUBLIC_KEY: &str = include_str!("fixtures/ssh_login_test.pub");

fn public_key() -> String {
    PublicKey::from_openssh(PUBLIC_KEY)
        .expect("the fixture is a public key")
        .to_openssh()
        .expect("the key encodes")
}

fn fingerprint() -> String {
    PublicKey::from_openssh(PUBLIC_KEY)
        .expect("the fixture is a public key")
        .fingerprint(HashAlg::Sha256)
        .to_string()
}

#[laravel::test]
async fn an_agent_can_log_in_after_the_user_approves(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let started = app
        .post("/api/agent/login")
        .json(json!({ "name": "Claude Code" }))
        .await;

    started
        .assert_ok()
        .assert_json_path("interval", 2)
        .assert_json_path_where("user_code", |code: String| code.len() == 9);

    let body = started.json();
    let device_code = body["device_code"].as_str().unwrap().to_owned();
    let user_code = body["user_code"].as_str().unwrap().to_owned();

    app.post(format!("/activate/{user_code}"))
        .acting_as(&user)
        .form([("decision", "approve")])
        .await
        .assert_redirect_to("/dashboard");

    app.post("/api/agent/login/token")
        .json(json!({ "device_code": device_code }))
        .await
        .assert_ok()
        .assert_json_path("token_type", "Bearer")
        .assert_json_path("user.email", &user.email);

    Ok(())
}

#[laravel::test]
async fn approving_a_login_does_not_link_the_agents_ssh_key(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let started = app
        .post("/api/agent/login")
        .json(json!({ "name": "Claude Code", "public_key": public_key() }))
        .await;

    started.assert_ok().assert_json_missing_path("ssh_key");

    let body = started.json();
    let device_code = body["device_code"].as_str().unwrap().to_owned();
    let user_code = body["user_code"].as_str().unwrap().to_owned();

    app.post(format!("/activate/{user_code}"))
        .acting_as(&user)
        .form([("decision", "approve")])
        .await
        .assert_redirect_to("/dashboard");

    app.assert_database_count("ssh_keys", 0).await;

    app.post("/api/agent/login/token")
        .json(json!({ "device_code": device_code }))
        .await
        .assert_ok()
        .assert_json_path("user.id", user.id);

    Ok(())
}

#[laravel::test]
async fn a_device_code_can_only_be_used_once(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let started = app
        .post("/api/agent/login")
        .json(json!({ "name": "Claude Code" }))
        .await;
    let body = started.json();
    let device_code = body["device_code"].as_str().unwrap().to_owned();
    let user_code = body["user_code"].as_str().unwrap().to_owned();

    app.post(format!("/activate/{user_code}"))
        .acting_as(&user)
        .form([("decision", "approve")])
        .await
        .assert_redirect_to("/dashboard");

    app.post("/api/agent/login/token")
        .json(json!({ "device_code": device_code }))
        .await
        .assert_ok();

    app.post("/api/agent/login/token")
        .json(json!({ "device_code": device_code }))
        .await
        .assert_status(409)
        .assert_json_path("error", "device_code_used");

    Ok(())
}

#[laravel::test]
async fn denying_a_login_does_not_link_the_key(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let started = app
        .post("/api/agent/login")
        .json(json!({ "name": "Claude Code", "public_key": public_key() }))
        .await;

    let body = started.json();
    let user_code = body["user_code"].as_str().unwrap().to_owned();

    app.post(format!("/activate/{user_code}"))
        .acting_as(&user)
        .form([("decision", "deny")])
        .await
        .assert_redirect_to("/dashboard");

    app.assert_database_count("ssh_keys", 0).await;

    Ok(())
}

#[laravel::test]
async fn approving_ignores_a_public_key_owned_by_another_account(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = User::factory().create().await?;

    create!(SshKey {
        user_id: owner.id,
        fingerprint: fingerprint(),
        public_key: public_key(),
        label: "Owner key".to_owned(),
    })
    .await?;

    let started = app
        .post("/api/agent/login")
        .json(json!({ "name": "Claude Code", "public_key": public_key() }))
        .await;

    let body = started.json();
    let device_code = body["device_code"].as_str().unwrap().to_owned();
    let user_code = body["user_code"].as_str().unwrap().to_owned();

    app.post(format!("/activate/{user_code}"))
        .acting_as(&other)
        .form([("decision", "approve")])
        .await
        .assert_redirect_to("/dashboard");

    app.post("/api/agent/login/token")
        .json(json!({ "device_code": device_code }))
        .await
        .assert_ok()
        .assert_json_path("user.id", other.id);

    app.assert_database_has("ssh_keys", json!({ "user_id": owner.id, "fingerprint": fingerprint() }))
        .await;
    app.assert_database_count("ssh_keys", 1).await;

    Ok(())
}

#[laravel::test]
async fn the_user_can_deny_an_agent(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let started = app
        .post("/api/agent/login")
        .json(json!({ "name": "A suspicious agent" }))
        .await;

    let body = started.json();
    let device_code = body["device_code"].as_str().unwrap().to_owned();
    let user_code = body["user_code"].as_str().unwrap().to_owned();

    app.post(format!("/activate/{user_code}"))
        .acting_as(&user)
        .form([("decision", "deny")])
        .await
        .assert_redirect_to("/dashboard");

    app.post("/api/agent/login/token")
        .json(json!({ "device_code": device_code }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn polling_before_approval_reports_pending(app: Application) {
    let started = app.post("/api/agent/login").json(json!({ "name": "Slow agent" })).await;

    let device_code = started.json()["device_code"].as_str().unwrap().to_owned();

    app.post("/api/agent/login/token")
        .json(json!({ "device_code": device_code }))
        .await
        .assert_accepted()
        .assert_json_path("status", "pending");
}

#[laravel::test]
async fn activation_requires_login(app: Application) {
    app.get("/activate/ABCD-EFGH").await.assert_redirect_to("/login");
}
