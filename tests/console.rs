use app::models::{Artifact, ArtifactVersion, User, Visibility};
use app::support::artifacts::generate_public_id;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_dashboard_requires_a_login(app: Application) {
    app.get("/dashboard").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_dashboard_lists_only_your_artifacts(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;

    create!(Artifact {
        public_id: generate_public_id(),
        slug: "mine",
        title: "My converter",
        visibility: Visibility::Unlisted,
        entry_point: "index.html",
        version: 1,
        user: &user,
    })
    .await?;

    create!(Artifact {
        public_id: generate_public_id(),
        slug: "theirs",
        title: "Someone else's thing",
        visibility: Visibility::Unlisted,
        entry_point: "index.html",
        version: 1,
        user: &other,
    })
    .await?;

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("My converter")
        .assert_dont_see("Someone else's thing");

    Ok(())
}

#[laravel::test]
async fn the_artifact_page_can_change_visibility(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let artifact = create!(Artifact {
        public_id: generate_public_id(),
        slug: "convert",
        title: "Converter",
        description: "Before",
        visibility: Visibility::Unlisted,
        entry_point: "index.html",
        version: 1,
        user: &user,
    })
    .await?;

    app.get("/artifacts/convert")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("Converter");

    app.post("/artifacts/convert")
        .acting_as(&user)
        .form([
            ("_method", "PUT"),
            ("title", "New converter"),
            ("description", "After"),
            ("visibility", "private"),
        ])
        .await
        .assert_redirect_to("/artifacts/convert");

    let updated = Artifact::find(artifact.id).await?.unwrap();

    assert_eq!(updated.title, "New converter");
    assert_eq!(updated.visibility, Visibility::Private);

    Ok(())
}

#[laravel::test]
async fn the_artifact_page_lists_version_history(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let artifact = create!(Artifact {
        public_id: generate_public_id(),
        slug: "convert",
        title: "Converter",
        visibility: Visibility::Unlisted,
        entry_point: "home.html",
        version: 2,
        user: &user,
    })
    .await?;

    create!(ArtifactVersion {
        artifact_id: artifact.id,
        version: 1,
        entry_point: "index.html",
    })
    .await?;

    create!(ArtifactVersion {
        artifact_id: artifact.id,
        version: 2,
        entry_point: "home.html",
    })
    .await?;

    app.get("/artifacts/convert")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("Version history")
        .assert_see("Version 1")
        .assert_see("Version 2")
        .assert_see("Current")
        .assert_see(&artifact.version_url(1))
        .assert_dont_see("/open");

    app.get("/artifacts/convert/open")
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_private_artifact_page_links_a_direct_grant(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let artifact = create!(Artifact {
        public_id: generate_public_id(),
        slug: "secret",
        title: "Secret",
        visibility: Visibility::Private,
        entry_point: "index.html",
        version: 1,
        user: &user,
    })
    .await?;

    create!(ArtifactVersion {
        artifact_id: artifact.id,
        version: 1,
        entry_point: "index.html",
    })
    .await?;

    app.get("/artifacts/secret")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("/_grant/")
        .assert_dont_see("/artifacts/secret/open");

    Ok(())
}

#[laravel::test]
async fn another_user_cannot_manage_your_artifact(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = User::factory().create().await?;

    create!(Artifact {
        public_id: generate_public_id(),
        slug: "mine",
        title: "Mine",
        visibility: Visibility::Unlisted,
        entry_point: "index.html",
        version: 1,
        user: &owner,
    })
    .await?;

    app.get("/artifacts/mine").acting_as(&other).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_login_page_renders(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_view_is("auth.login")
        .assert_see("Sign in");
}

#[laravel::test]
async fn the_activation_page_renders(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/activate")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("Enter your code");

    Ok(())
}

#[laravel::test]
async fn the_agent_skill_is_public_markdown(app: Application) {
    app.get("/skill.md")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "text/markdown")
        .assert_see("/api/agent/login")
        .assert_see("/api/artifacts/inches-to-cm");
}
