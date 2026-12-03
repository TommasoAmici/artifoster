use app::models::{AgentToken, Artifact, User};
use app::support::artifacts::{grant_url, grant_url_for};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

async fn agent_token(user: &User) -> laravel::Result<String> {
    let token = AgentToken::generate();

    create!(AgentToken {
        name: "Test agent",
        token_hash: AgentToken::hash(&token),
        expires_at: laravel::now().plus(90.days()).timestamp(),
        user,
    })
    .await?;

    Ok(token)
}

#[laravel::test]
async fn expired_agent_tokens_are_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = AgentToken::generate();

    create!(AgentToken {
        name: "Expired agent",
        token_hash: AgentToken::hash(&token),
        expires_at: laravel::now().minus(1.minutes()).timestamp(),
        user: &user,
    })
    .await?;

    app.get("/api/artifacts").token(&token).await.assert_unauthorized();

    Ok(())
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
        .assert_json_path_where("public_id", |public_id: String| public_id.len() == 22)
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
async fn publishing_again_keeps_the_previous_version_available(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = agent_token(&user).await?;

    app.put("/api/artifacts/inches-to-cm")
        .token(&token)
        .json(page("first"))
        .await
        .assert_created()
        .assert_json_path("version", 1)
        .assert_json_path_where("version_url", |url: String| url.contains("/v/1/"));

    app.put("/api/artifacts/inches-to-cm")
        .token(&token)
        .json(page("second"))
        .await
        .assert_ok()
        .assert_json_path("version", 2)
        .assert_json_path_where("version_url", |url: String| url.contains("/v/2/"));

    let artifact = published(&user, "inches-to-cm").await?;
    let first = artifact.version_path(1);
    let second = artifact.version_path(2);

    app.get(&first)
        .await
        .assert_ok()
        .assert_see("first")
        .assert_header("cache-control", "private, no-store");

    app.get(&second)
        .await
        .assert_ok()
        .assert_see("second")
        .assert_header("cache-control", "private, no-store");
    app.get(artifact.public_path())
        .await
        .assert_ok()
        .assert_see("second")
        .assert_header("cache-control", "private, no-store");
    app.get(artifact.version_path(3)).await.assert_not_found();

    app.assert_database_count("artifacts", 1).await;
    app.assert_database_count("artifact_versions", 2).await;
    app.assert_database_count("artifact_files", 4).await;

    Ok(())
}

#[laravel::test]
async fn public_versioned_responses_revalidate(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = agent_token(&user).await?;

    let mut payload = page("first");
    payload["visibility"] = json!("public");

    app.put("/api/artifacts/public-site")
        .token(&token)
        .json(payload)
        .await
        .assert_created();

    let artifact = published(&user, "public-site").await?;

    app.get(artifact.version_path(1))
        .await
        .assert_ok()
        .assert_header("cache-control", "public, max-age=0, must-revalidate");
    app.get(artifact.public_path())
        .await
        .assert_ok()
        .assert_header("cache-control", "public, max-age=0, must-revalidate");

    Ok(())
}

#[laravel::test]
async fn owners_can_delete_an_old_version(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = agent_token(&user).await?;

    app.put("/api/artifacts/site")
        .token(&token)
        .json(page("first"))
        .await
        .assert_created();

    app.put("/api/artifacts/site")
        .token(&token)
        .json(page("second"))
        .await
        .assert_ok();

    let artifact = published(&user, "site").await?;
    let first = artifact.version_path(1);
    let second = artifact.version_path(2);

    app.post("/artifacts/site/versions/1")
        .acting_as(&user)
        .form([("_method", "DELETE")])
        .await
        .assert_redirect_to("/artifacts/site");

    app.assert_database_count("artifact_versions", 1).await;
    app.assert_database_count("artifact_files", 2).await;

    app.get(&first).await.assert_not_found();
    app.get(&second).await.assert_ok().assert_see("second");
    app.get(artifact.public_path()).await.assert_ok().assert_see("second");

    app.post("/artifacts/site/versions/2")
        .acting_as(&user)
        .form([("_method", "DELETE")])
        .await
        .assert_conflict();

    app.assert_database_count("artifact_versions", 1).await;

    Ok(())
}

#[laravel::test]
async fn publishing_a_new_entry_point_keeps_the_old_version_whole(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = agent_token(&user).await?;

    app.put("/api/artifacts/site")
        .token(&token)
        .json(json!({
            "title": "Site",
            "entry_point": "index.html",
            "files": [
                { "path": "index.html", "content": "old home" },
                { "path": "app.css", "content": "old styles" },
            ],
        }))
        .await
        .assert_created();

    app.put("/api/artifacts/site")
        .token(&token)
        .json(json!({
            "entry_point": "home.html",
            "files": [
                { "path": "home.html", "content": "new home" },
            ],
        }))
        .await
        .assert_ok()
        .assert_json_path("version", 2);

    let artifact = published(&user, "site").await?;
    let first = artifact.version_path(1);
    let second = artifact.version_path(2);

    app.get(&first).await.assert_ok().assert_see("old home");
    app.get(format!("{first}app.css"))
        .await
        .assert_ok()
        .assert_see("old styles");
    app.get(&second).await.assert_ok().assert_see("new home");
    app.get(artifact.public_path()).await.assert_ok().assert_see("new home");
    app.get(format!("{second}index.html")).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn metadata_updates_do_not_create_a_version(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = agent_token(&user).await?;

    app.put("/api/artifacts/inches-to-cm")
        .token(&token)
        .json(page("first"))
        .await
        .assert_created();

    app.put("/api/artifacts/inches-to-cm")
        .token(&token)
        .json(json!({ "title": "A better converter" }))
        .await
        .assert_ok()
        .assert_json_path("version", 1);

    let artifact = published(&user, "inches-to-cm").await?;

    assert_eq!(artifact.title, "A better converter");
    app.get(artifact.public_path()).await.assert_ok().assert_see("first");

    app.assert_database_count("artifact_versions", 1).await;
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

    assert_ne!(owner_artifact.public_id, other_artifact.public_id);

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

    let mut second = page("private second");
    second["visibility"] = json!("private");

    app.put("/api/artifacts/secret")
        .token(&token)
        .json(second)
        .await
        .assert_ok()
        .assert_json_path("version", 2);

    let artifact = published(&user, "secret").await?;
    let path = artifact.public_path();
    let first = artifact.version_path(1);

    app.get(&path).await.assert_not_found();
    app.get(&first).await.assert_not_found();

    let public_id = artifact.public_id.clone();
    let url = app.scope(async || grant_url(&public_id)).await?;
    let grant_path = url
        .strip_prefix("http://localhost:8000")
        .expect("the grant URL uses the configured artifacts origin");

    let granted = app.get(grant_path).await;
    granted
        .assert_header("cache-control", "no-store")
        .assert_header("referrer-policy", "no-referrer")
        .assert_header_contains("location", "/_p/");
    assert!(granted.cookie("af_access").is_none());
    let target = granted.header("location").expect("the grant redirects").to_owned();

    app.get(&target).await.assert_ok().assert_see("private second");

    let version_target = first.clone();
    let url = app
        .scope(async || grant_url_for(&public_id, Some(&version_target)))
        .await?;
    let grant_path = url
        .strip_prefix("http://localhost:8000")
        .expect("the grant URL uses the configured artifacts origin");

    let granted = app.get(grant_path).await;
    granted.assert_header_contains("location", "/secret/v/1/");
    let target = granted.header("location").expect("the grant redirects").to_owned();

    app.get(&target)
        .await
        .assert_ok()
        .assert_see("private")
        .assert_header("cache-control", "private, no-store");

    Ok(())
}

#[laravel::test]
async fn grants_can_target_an_old_private_version(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = agent_token(&user).await?;

    let mut first = page("first");
    first["visibility"] = json!("private");

    app.put("/api/artifacts/secret")
        .token(&token)
        .json(first)
        .await
        .assert_created();

    let mut second = page("second");
    second["visibility"] = json!("private");

    app.put("/api/artifacts/secret")
        .token(&token)
        .json(second)
        .await
        .assert_ok();

    let artifact = published(&user, "secret").await?;
    let path = artifact.version_path(1);
    let public_id = artifact.public_id.clone();
    let target = path.clone();
    let url = app.scope(async || grant_url_for(&public_id, Some(&target))).await?;
    let grant_path = url
        .strip_prefix("http://localhost:8000")
        .expect("the grant URL uses the configured artifacts origin");

    let granted = app.get(grant_path).await;
    granted.assert_header_contains("location", "/secret/v/1/");
    assert!(granted.cookie("af_access").is_none());
    let target = granted.header("location").expect("the grant redirects").to_owned();

    app.get(&target).await.assert_ok().assert_see("first");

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
        .assert_json_count_at("versions", 1)
        .assert_json_path("versions.0.version", 1)
        .assert_json_path("versions.0.current", true)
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
async fn public_urls_require_the_exact_slug(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = agent_token(&user).await?;

    app.put("/api/artifacts/site")
        .token(&token)
        .json(page("home"))
        .await
        .assert_created();

    let artifact = published(&user, "site").await?;
    let path = artifact.public_path();
    let public_id = &artifact.public_id;

    app.get(format!("/a/{public_id}/another-slug/"))
        .await
        .assert_not_found();
    app.get(format!("/a/{public_id}/another-slug/index.html"))
        .await
        .assert_not_found();
    app.get(format!("/a/{public_id}/")).await.assert_not_found();
    app.get(format!("/a/{public_id}")).await.assert_not_found();
    app.get(format!("/a/{public_id}/site")).await.assert_redirect_to(&path);

    let version = artifact.version_path(1);
    app.get(format!("/a/{public_id}/another-slug/v/1/"))
        .await
        .assert_not_found();
    app.get(format!("/a/{public_id}/another-slug/v/1/index.html"))
        .await
        .assert_not_found();
    app.get(format!("/a/{public_id}/site/v/1"))
        .await
        .assert_redirect_to(&version);
    app.get(format!("/a/{public_id}/site/v/2/")).await.assert_not_found();

    app.get("/a/a/whatever/").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn making_an_artifact_private_hides_its_public_urls(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = agent_token(&user).await?;

    let mut payload = page("public");
    payload["visibility"] = json!("public");

    app.put("/api/artifacts/site")
        .token(&token)
        .json(payload)
        .await
        .assert_created();

    app.put("/api/artifacts/site")
        .token(&token)
        .json(json!({ "visibility": "private" }))
        .await
        .assert_ok();

    let artifact = published(&user, "site").await?;

    app.get(artifact.public_path()).await.assert_not_found();
    app.get(artifact.version_path(1)).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn another_users_private_artifact_stays_hidden(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = User::factory().create().await?;
    let token = agent_token(&owner).await?;

    let mut payload = page("secret");
    payload["visibility"] = json!("private");

    app.put("/api/artifacts/secret")
        .token(&token)
        .json(payload)
        .await
        .assert_created();

    let artifact = published(&owner, "secret").await?;
    let unknown_token = "a".repeat(43);

    app.get(artifact.public_path())
        .acting_as(&other)
        .await
        .assert_not_found();
    app.get(format!("/_p/{unknown_token}/{}/", artifact.slug))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn grant_tokens_are_bound_to_their_artifact(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = agent_token(&user).await?;

    for slug in ["secret", "other"] {
        let mut payload = page(slug);
        payload["visibility"] = json!("private");

        app.put(format!("/api/artifacts/{slug}"))
            .token(&token)
            .json(payload)
            .await
            .assert_created();
    }

    let secret = published(&user, "secret").await?;
    let other = published(&user, "other").await?;
    let public_id = secret.public_id.clone();

    let url = app.scope(async || grant_url(&public_id)).await?;
    let grant_path = url
        .strip_prefix("http://localhost:8000")
        .expect("the grant URL uses the configured artifacts origin");

    let granted = app.get(grant_path).await;
    let target = granted.header("location").expect("the grant redirects").to_owned();
    let cross_artifact = target.replace("/secret/", "/other/");

    app.get(&target).await.assert_ok().assert_see("secret");
    app.get(&cross_artifact).await.assert_not_found();
    app.get(other.public_path()).await.assert_not_found();

    Ok(())
}
