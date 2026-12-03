use app::models::{Artifact, ArtifactFile, ArtifactShare, ArtifactVersion, User, Visibility};
use app::support::artifacts::generate_public_id;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};

async fn private_artifact(user: &User, slug: &str) -> laravel::Result<Artifact> {
    let artifact = create!(Artifact {
        public_id: generate_public_id(),
        slug,
        title: "Private demo",
        visibility: Visibility::Private,
        entry_point: "index.html",
        version: 1,
        user,
    })
    .await?;

    let content = b"<h1>secret</h1>".to_vec();

    let version = create!(ArtifactVersion {
        artifact_id: artifact.id,
        version: 1,
        entry_point: "index.html",
    })
    .await?;

    create!(ArtifactFile {
        artifact_id: artifact.id,
        artifact_version_id: version.id,
        path: "index.html",
        content,
        content_type: "text/html; charset=utf-8",
        size: 17,
    })
    .await?;

    Ok(artifact)
}

async fn store_share(
    artifact: &Artifact,
    token: &str,
    expires_at: Option<Timestamp>,
) -> laravel::Result<ArtifactShare> {
    create!(ArtifactShare {
        artifact_id: artifact.id,
        token_hash: ArtifactShare::hash(token),
        expires_at,
    })
    .await
}

fn share_path(token: &str) -> String {
    format!("/_share/{token}")
}

#[laravel::test]
async fn owners_create_a_share_link_that_is_shown_once(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let artifact = private_artifact(&user, "private-demo").await?;

    let created = app
        .post("/artifacts/private-demo/shares")
        .acting_as(&user)
        .form([("lifetime", "seven_days")])
        .await;

    created.assert_redirect_to("/artifacts/private-demo");
    app.assert_database_has("artifact_shares", json!({ "artifact_id": artifact.id }))
        .await;

    app.get("/artifacts/private-demo")
        .with_cookies_from(&created)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("Copy this link now")
        .assert_see("/_share/");

    app.get("/artifacts/private-demo")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_dont_see("Copy this link now");

    Ok(())
}

#[laravel::test]
async fn a_share_token_grants_access_without_a_cookie(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let artifact = private_artifact(&user, "private-demo").await?;
    let token = "share-token-one";
    let share = store_share(&artifact, token, None).await?;

    app.get(artifact.public_path()).await.assert_not_found();

    let granted = app.get(share_path(token)).await;
    granted
        .assert_header("cache-control", "no-store")
        .assert_header("referrer-policy", "no-referrer")
        .assert_header_contains("location", "/_p/");
    assert!(granted.cookie("af_access").is_none());

    let target = granted.header("location").expect("the share redirects").to_owned();
    app.get(&target)
        .await
        .assert_ok()
        .assert_see("secret")
        .assert_header("cache-control", "private, no-store")
        .assert_header("x-robots-tag", "noindex");

    let used = ArtifactShare::find(share.id).await?.expect("the share still exists");
    assert!(used.last_used_at.is_some());

    Ok(())
}

#[laravel::test]
async fn expired_share_links_stop_working(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let artifact = private_artifact(&user, "private-demo").await?;
    let token = "expired-token";
    let expires = laravel::now().plus(1.day()).timestamp();
    store_share(&artifact, token, Some(expires)).await?;

    app.travel(2.days());

    app.get(share_path(token)).await.assert_not_found();
    app.get(format!("/_p/{token}/private-demo/")).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn revoking_a_share_link_invalidates_existing_access(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let artifact = private_artifact(&user, "private-demo").await?;
    let token = "revoked-token";
    let share = store_share(&artifact, token, None).await?;

    let granted = app.get(share_path(token)).await;
    let target = granted.header("location").expect("the share redirects").to_owned();
    app.get(&target).await.assert_ok().assert_see("secret");

    app.post(format!("/artifacts/private-demo/shares/{}", share.id))
        .acting_as(&user)
        .form([("_method", "DELETE")])
        .await
        .assert_redirect_to("/artifacts/private-demo");

    app.assert_database_count("artifact_shares", 0).await;

    app.get(share_path(token)).await.assert_not_found();
    app.get(&target).await.assert_not_found();
    app.get(artifact.public_path()).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn share_access_is_bound_to_one_artifact(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let artifact = private_artifact(&user, "private-demo").await?;
    let other = private_artifact(&user, "other-demo").await?;
    let token = "bound-token";
    store_share(&artifact, token, None).await?;

    let granted = app.get(share_path(token)).await;
    let target = granted.header("location").expect("the share redirects").to_owned();
    app.get(&target).await.assert_ok().assert_see("secret");

    app.get(format!("/_p/{token}/{}/", other.slug)).await.assert_not_found();
    app.get(other.public_path()).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn only_the_owner_can_manage_share_links(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = User::factory().create().await?;
    private_artifact(&owner, "private-demo").await?;

    app.post("/artifacts/private-demo/shares")
        .acting_as(&other)
        .form([("lifetime", "never")])
        .await
        .assert_not_found();

    app.post("/artifacts/private-demo/shares")
        .acting_as(&owner)
        .form([("lifetime", "never")])
        .await
        .assert_redirect_to("/artifacts/private-demo");

    let share = ArtifactShare::query()
        .first()
        .await?
        .expect("the share link was stored");

    app.post(format!("/artifacts/private-demo/shares/{}", share.id))
        .acting_as(&other)
        .form([("_method", "DELETE")])
        .await
        .assert_not_found();

    app.assert_database_count("artifact_shares", 1).await;

    Ok(())
}

#[laravel::test]
async fn creating_a_share_link_requires_a_login(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    private_artifact(&owner, "private-demo").await?;

    app.post("/artifacts/private-demo/shares")
        .form([("lifetime", "never")])
        .await
        .assert_redirect_to("/login");

    app.assert_database_count("artifact_shares", 0).await;

    Ok(())
}
