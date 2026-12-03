use laravel::config::app::Environment;
use laravel::config::cors::Allowed;
use laravel::foundation::ApplicationBuilder;
use laravel::http::MiddlewareConfig;
use laravel::{Application, model};
use url::Url;

use crate::config::Artifacts;
use crate::models::User;
use crate::routes;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .routes(routes::artifacts::routes)
                .health("/up");
        })
        .with_config(|config, env| {
            let origins = env
                .get::<String>("APP_URL")
                .map(|origin| origin.trim_end_matches('/').to_owned())
                .into_iter()
                .collect::<Vec<_>>();

            config.cors.paths = vec!["api/*".to_owned()];
            config.cors.origins = Allowed::only(origins);
            config.cors.credentials = false;
        })
        .with_middleware(|middleware, config| {
            guard_artifact_origin(config);
            configure_trusted_proxies(middleware);
        })
}

pub fn create() -> Application {
    configure().create()
}

/// Refuse to start when artifacts would share a host with the console.
///
/// Artifacts are untrusted JavaScript. Giving them the console's origin lets them
/// read the CSRF token and the session page, which turns any published artifact
/// into account takeover. Cookies ignore ports, so the hosts must differ too.
fn guard_artifact_origin(config: &laravel::config::Config) {
    if config.app.env == Environment::Testing {
        return;
    }

    let artifacts = config.section::<Artifacts>();

    if same_host(&config.app.url, artifacts.host()) {
        panic!(
            "ARTIFACTS_URL must use a different host from APP_URL: artifacts run untrusted \
             JavaScript and must not share an origin with the console (APP_URL={}, ARTIFACTS_URL={})",
            config.app.url, artifacts.url
        );
    }
}

fn same_host(app_url: &str, artifacts_host: &str) -> bool {
    Url::parse(app_url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .is_some_and(|host| host.eq_ignore_ascii_case(artifacts_host))
}

/// Trust the reverse proxies named in `TRUSTED_PROXIES`, such as `10.0.0.0/8`.
///
/// Without this, every request behind a proxy looks like it came from the proxy:
/// per-IP throttles collapse into one global bucket. Never list `*` unless the
/// proxy overwrites `X-Forwarded-For` itself.
fn configure_trusted_proxies(middleware: &mut MiddlewareConfig) {
    let Ok(proxies) = std::env::var("TRUSTED_PROXIES") else {
        return;
    };

    let proxies = proxies
        .split(',')
        .map(str::trim)
        .filter(|proxy| !proxy.is_empty())
        .collect::<Vec<_>>();

    if !proxies.is_empty() {
        middleware.trust_proxies(proxies);
    }
}

#[cfg(test)]
mod tests {
    use super::same_host;

    #[test]
    fn compares_hosts_not_ports_and_ignores_case() {
        assert!(same_host("http://same.example:8000", "same.example"));
        assert!(same_host("https://SAME.example", "same.example"));
        assert!(same_host("https://same.example", "SAME.example"));
        assert!(!same_host("https://one.example", "two.example"));
    }
}
