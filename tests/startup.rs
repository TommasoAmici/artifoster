// The startup guard builds a second application, so keep it in its own test
// binary: the shared test application would otherwise see the production config.

#[test]
#[should_panic(expected = "ARTIFACTS_URL must use a different host from APP_URL")]
fn refuses_a_same_host_artifact_origin() {
    let _ = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("APP_URL", "https://same.example"),
            ("ARTIFACTS_URL", "https://same.example"),
        ])
        .create();
}
