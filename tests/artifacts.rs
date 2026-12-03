use app::models::{AgentToken, Artifact, User};
use app::support::artifacts::{access_cookie_value, grant_url};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn agent_token(user: &User) -> laravel::Result<String> {
    let token = AgentToken::generate();

    create!(AgentToken {
        name: "Test agent",
        token_hash: AgentToken::hash(&token),
        user,
    })
    .await?;

    Ok(token)
}

fn page(body: &str) -> serde_json::Value {
    json!({
        "title": "Inches to centimeters",
        "description": "A tiny converter.",
        "visibility": "unlisted",
        "entry_point": "index.html",
        "files": [
            { "path": "index.html", "content": body },
            { "path": "app.css", "content": "body { font-family: sans-serif; }" },
        ],
    })
}

#[laravel::test]
async fn agents_can_publish_and_serve_an_artifact(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = agent_token(&user).await?;

    app.put("/api/artifacts/inches-to-cm")
        .token(&token)
        .json(page("<h1 id=\"answer\">2.54 cm</h1>"))
        .await
        .assert_created()
        .assert_json_path("slug", "inches-to-cm")
        .assert_json_path("url", "http://localhost:8000/a/inches-to-cm/")
        .assert_json_path("version", 1);

    app.get("/a/inches-to-cm/")
        .await
        .assert_ok()
        .assert_see("2.54 cm")
        .assert_header("content-type", "text/html; charset=utf-8");

    app.get("/a/inches-to-cm/app.css")
        .await
        .assert_ok()
        .assert_header("content-type", "text/css; charset=utf-8");

    app.assert_database_has("artifacts", json!({ "slug": "inches-to-cm", "user_id": user.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn publishing_twice_updates_the_artifact_in_place(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = agent_token(&user).await?;

    app.put("/api/artifacts/inches-to-cm")
        .token(&token)
        .json(page("first"))
        .await
        .assert_created();

    app.put("/api/artifacts/inches-to-cm")
        .token(&token)
        .json(page("second"))
        .await
        .assert_ok()
        .assert_json_path("version", 2);

    app.get("/a/inches-to-cm/").await.assert_ok().assert_see("second");

    app.assert_database_count("artifacts", 1).await;
    app.assert_database_count("artifact_files", 2).await;

    Ok(())
}

#[laravel::test]
async fn publishing_requires_an_agent_token(app: Application) {
    app.put("/api/artifacts/nope")
        .json(page("secret"))
        .await
        .assert_unauthorized();
}

#[laravel::test]
async fn agents_cannot_overwrite_someone_elses_artifact(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = User::factory().create().await?;
    let token = agent_token(&other).await?;

    create!(Artifact {
        slug: "taken",
        title: "Taken",
        visibility: app::models::Visibility::Unlisted,
        entry_point: "index.html",
        version: 1,
        user: &owner,
    })
    .await?;

    app.put("/api/artifacts/taken")
        .token(&token)
        .json(page("stolen"))
        .await
        .assert_not_found();

    app.get("/a/taken/").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn private_artifacts_require_a_grant(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = agent_token(&user).await?;

    let mut payload = page("private");
    payload["visibility"] = json!("private");

    app.put("/api/artifacts/secret")
        .token(&token)
        .json(payload)
        .await
        .assert_created();

    app.get("/a/secret/").await.assert_not_found();

    let url = app.scope(async || grant_url("secret")).await?;
    let grant_path = url
        .strip_prefix("http://localhost:8000")
        .expect("the grant URL uses the configured artifacts origin");

    let granted = app.get(grant_path).await;
    granted.assert_redirect_to("/a/secret/");
    let cookie = granted.cookie("af_access").expect("the grant sets an access cookie");

    app.get("/a/secret/")
        .cookie("af_access", &cookie)
        .await
        .assert_ok()
        .assert_see("private");

    Ok(())
}

#[laravel::test]
async fn unlisted_artifacts_are_not_indexed(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = agent_token(&user).await?;

    app.put("/api/artifacts/quiet")
        .token(&token)
        .json(page("quiet"))
        .await
        .assert_created();

    app.get("/a/quiet/")
        .await
        .assert_ok()
        .assert_header("x-robots-tag", "noindex");

    Ok(())
}

#[laravel::test]
async fn an_agent_can_list_and_delete_its_artifacts(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = agent_token(&user).await?;

    app.put("/api/artifacts/one")
        .token(&token)
        .json(page("one"))
        .await
        .assert_created();

    app.get("/api/artifacts")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_count_at("artifacts", 1)
        .assert_json_path("artifacts.0.slug", "one");

    app.get("/api/artifacts/one")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_fragment(json!({
            "path": "index.html",
            "content": "one",
        }));

    app.delete("/api/artifacts/one").token(&token).await.assert_no_content();

    app.get("/a/one/").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn directory_indexes_and_client_side_routes_resolve(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = agent_token(&user).await?;

    app.put("/api/artifacts/site")
        .token(&token)
        .json(json!({
            "title": "Site",
            "files": [
                { "path": "index.html", "content": "home" },
                { "path": "app.js", "content": "console.log('app')" },
                { "path": "docs/index.html", "content": "docs" },
            ],
        }))
        .await
        .assert_created();

    app.get("/a/site/docs").await.assert_ok().assert_see("docs");
    app.get("/a/site/some/client/route")
        .await
        .assert_ok()
        .assert_see("home");
    app.get("/a/site/app.js").await.assert_ok().assert_see("console.log");

    Ok(())
}

#[laravel::test]
async fn access_cookie_values_are_bound_to_their_artifact(app: Application) -> laravel::Result<()> {
    let (valid, other) = app
        .scope(async || {
            let value = access_cookie_value("secret")?;

            Ok::<_, laravel::Error>((
                app::support::artifacts::access_cookie_is_valid("secret", &value),
                app::support::artifacts::access_cookie_is_valid("other", &value),
            ))
        })
        .await?;

    assert!(valid);
    assert!(!other);

    Ok(())
}
