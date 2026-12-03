use app::models::User;
use laravel::testing::prelude::*;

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
