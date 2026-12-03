use laravel::testing::prelude::*;

#[laravel::test]
async fn the_api_reports_laravels_version(app: Application) {
    app.get("/api/version")
        .await
        .assert_ok()
        .assert_json(json!({ "laravel": laravel::VERSION }));
}

#[laravel::test]
async fn cross_origin_requests_get_no_cors_permission(app: Application) {
    app.get("/api/version")
        .header("origin", "https://evil.example")
        .await
        .assert_ok()
        .assert_header_missing("access-control-allow-origin");
}

#[laravel::test]
async fn the_console_origin_may_call_the_api(app: Application) {
    app.get("/api/version")
        .header("origin", "http://localhost:8000")
        .await
        .assert_ok()
        .assert_header_present("access-control-allow-origin");
}
