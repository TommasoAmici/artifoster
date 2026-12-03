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

async fn published(user: &User, slug: &str) -> laravel::Result<Artifact> {
    let Some(artifact) = Artifact::first_where(Artifact::user_id.eq(user.id) & Artifact::slug.eq(slug)).await? else {
        panic!("expected {slug} to be published");
    };

    Ok(artifact)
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
        .assert_json_path_where("sqid", |sqid: String| !sqid.is_empty())
        .assert_json_path_where("url", |url: String| {
            url.contains("/a/") && url.ends_with("/inches-to-cm/")
        })
        .assert_json_path("version", 1);

    let artifact = published(&user, "inches-to-cm").await?;

    app.get(artifact.public_path())
        .await
        .assert_ok()
        .assert_see("2.54 cm")
        .assert_header("content-type", "text/html; charset=utf-8");

    app.get(format!("{}app.css", artifact.public_path()))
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

    let artifact = published(&user, "inches-to-cm").await?;

    app.get(artifact.public_path()).await.assert_ok().assert_see("second");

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
async fn users_can_publish_artifacts_with_the_same_slug(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = User::factory().create().await?;
    let owner_token = agent_token(&owner).await?;
    let other_token = agent_token(&other).await?;

    app.put("/api/artifacts/shared")
        .token(&owner_token)
        .json(page("owner"))
        .await
        .assert_created();

    app.put("/api/artifacts/shared")
        .token(&other_token)
        .json(page("other"))
        .await
        .assert_created();

    let owner_artifact = published(&owner, "shared").await?;
    let other_artifact = published(&other, "shared").await?;

    assert_ne!(owner_artifact.sqid(), other_artifact.sqid());

    app.get(owner_artifact.public_path())
        .await
        .assert_ok()
        .assert_see("owner");
    app.get(other_artifact.public_path())
        .await
        .assert_ok()
        .assert_see("other");

    app.assert_database_count("artifacts", 2).await;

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

    let artifact = published(&user, "secret").await?;
    let path = artifact.public_path();

    app.get(&path).await.assert_not_found();

    let sqid = artifact.sqid();
    let url = app.scope(async || grant_url(&sqid)).await?;
    let grant_path = url
        .strip_prefix("http://localhost:8000")
        .expect("the grant URL uses the configured artifacts origin");

    let granted = app.get(grant_path).await;
    granted.assert_redirect_to(&path);
    let cookie = granted.cookie("af_access").expect("the grant sets an access cookie");

    app.get(&path)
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

    let artifact = published(&user, "quiet").await?;

    app.get(artifact.public_path())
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

    let artifact = published(&user, "one").await?;
    let path = artifact.public_path();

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

    app.get(&path).await.assert_not_found();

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

    let artifact = published(&user, "site").await?;
    let path = artifact.public_path();

    app.get(format!("{path}docs")).await.assert_ok().assert_see("docs");
    app.get(format!("{path}some/client/route"))
        .await
        .assert_ok()
        .assert_see("home");
    app.get(format!("{path}app.js"))
        .await
        .assert_ok()
        .assert_see("console.log");

    Ok(())
}

#[laravel::test]
async fn public_urls_canonicalize_the_slug_and_trailing_slash(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = agent_token(&user).await?;

    app.put("/api/artifacts/site")
        .token(&token)
        .json(page("home"))
        .await
        .assert_created();

    let artifact = published(&user, "site").await?;
    let path = artifact.public_path();
    let sqid = artifact.sqid();

    app.get(format!("/a/{sqid}/another-slug/"))
        .await
        .assert_redirect_to(&path);
    app.get(format!("/a/{sqid}/")).await.assert_redirect_to(&path);
    app.get(format!("/a/{sqid}/site")).await.assert_redirect_to(&path);

    app.get("/a/a/whatever/").await.assert_not_found();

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
