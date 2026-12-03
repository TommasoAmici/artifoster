use app::models::{
    Artifact, ArtifactShare, ArtifactVersion, DeviceAuthorization, DeviceStatus, LoginLink, SshChallenge,
    SshChallengeKind, SshLinkCode, User, Visibility,
};
use app::support::artifacts::generate_public_id;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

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
async fn console_pages_cannot_be_framed(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_header("x-frame-options", "DENY")
        .assert_header_contains("content-security-policy", "frame-ancestors 'none'")
        .assert_header("referrer-policy", "no-referrer")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cross-origin-opener-policy", "same-origin");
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
async fn the_security_prune_command_removes_only_expired_records(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let artifact = create!(Artifact {
        public_id: generate_public_id(),
        slug: "prune",
        title: "Prune",
        visibility: Visibility::Unlisted,
        entry_point: "index.html",
        version: 1,
        user: &user,
    })
    .await?;
    let expired = laravel::now().minus(1.minutes()).timestamp();
    let active = laravel::now().plus(1.hours()).timestamp();

    for (suffix, expires_at) in [("expired", expired), ("active", active)] {
        create!(SshChallenge {
            kind: SshChallengeKind::Login,
            challenge_hash: format!("challenge-{suffix}"),
            public_key: "key".to_owned(),
            fingerprint: "fingerprint".to_owned(),
            key_label: "label".to_owned(),
            device_name: "agent".to_owned(),
            expires_at,
        })
        .await?;

        create!(SshLinkCode {
            user_id: user.id,
            code_hash: format!("link-code-{suffix}"),
            expires_at,
        })
        .await?;

        create!(LoginLink {
            user_id: user.id,
            token_hash: format!("login-link-{suffix}"),
            expires_at,
        })
        .await?;

        create!(DeviceAuthorization {
            device_code_hash: format!("device-code-{suffix}"),
            user_code_hash: format!("user-code-{suffix}"),
            device_name: "agent".to_owned(),
            status: DeviceStatus::Pending,
            expires_at,
        })
        .await?;

        create!(ArtifactShare {
            artifact_id: artifact.id,
            token_hash: format!("share-{suffix}"),
            token_encrypted: "unused".to_owned(),
            expires_at: Some(expires_at),
        })
        .await?;
    }

    app.command("security:prune").await.assert_successful();

    app.assert_database_count("ssh_challenges", 1).await;
    app.assert_database_count("ssh_link_codes", 1).await;
    app.assert_database_count("login_links", 1).await;
    app.assert_database_count("device_authorizations", 1).await;
    app.assert_database_count("artifact_shares", 1).await;
    app.assert_database_has("ssh_challenges", json!({ "challenge_hash": "challenge-active" }))
        .await;
    app.assert_database_has("artifact_shares", json!({ "token_hash": "share-active" }))
        .await;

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
