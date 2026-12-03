use app::models::User;
use laravel::auth::social::{self, Provider};
use laravel::testing::prelude::*;

#[laravel::test]
async fn people_can_sign_in_with_github(app: Application) {
    let _social = social::fake().with(
        Provider::GITHUB,
        social::User::fake("github-42")
            .name("Taylor Otwell")
            .verified_email("taylor@example.com"),
    );

    app.get("/auth/github/redirect").await.assert_redirect();

    let response = app.get("/auth/github/callback").await;

    response.assert_redirect_to("/dashboard");

    app.get("/dashboard")
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_see("Artifacts");

    app.assert_database_has(
        "users",
        json!({ "email": "taylor@example.com", "provider_id": "github-42" }),
    )
    .await;
}

#[laravel::test]
async fn signing_in_again_reuses_the_same_user(app: Application) -> laravel::Result<()> {
    let _social = social::fake().with(
        Provider::GITHUB,
        social::User::fake("github-42")
            .name("Taylor Otwell")
            .verified_email("taylor@example.com"),
    );

    app.get("/auth/github/callback").await.assert_redirect();

    let user = User::first_where(User::email.eq("taylor@example.com")).await?.unwrap();

    app.get("/auth/github/callback").await.assert_redirect_to("/dashboard");

    assert_eq!(
        User::first_where(User::email.eq("taylor@example.com"))
            .await?
            .unwrap()
            .id,
        user.id
    );

    app.assert_database_count("users", 1).await;

    Ok(())
}
