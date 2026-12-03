use laravel::config;
use laravel::config::cors::{Allowed, Cors};
use laravel::time::ToSpan;

/// Cross-origin access to the agent API.
///
/// Fail closed by default. `src/app.rs` allows the console's `APP_URL` through the
/// `with_config` callback; an empty list denies every cross-origin request.
#[config::section]
fn cors() -> Cors {
    Cors {
        paths: vec!["api/*".to_owned()],
        methods: Allowed::Any,
        origins: Allowed::only(Vec::<String>::new()),
        origin_patterns: Vec::new(),
        headers: Allowed::Any,
        exposed_headers: Vec::new(),
        max_age: Some(0.seconds().into()),
        credentials: false,
    }
}
