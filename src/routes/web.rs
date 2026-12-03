use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{
    account, activations, agent_tokens, artifact_shares, auth, dashboard, login_links, manage_artifacts, passkeys,
    skill, ssh_keys, welcome,
};
use crate::http::middleware::{security_headers, share_user};

pub fn routes(route: &mut Router) {
    route.middleware((share_user, security_headers)).group(|route| {
        route.get("/", welcome::show);
        route.get("/skill.md", skill::show);
        route.get("/artifoster-login.py", skill::script);

        route.middleware(RedirectIfAuthenticated).group(|route| {
            route.get("/login", auth::show_login);
            route.get("/register", passkeys::register_page);

            route
                .post("/webauthn/register/options", passkeys::register_options)
                .middleware(Throttle::per_minute(30));
            route
                .post("/webauthn/register/verify", passkeys::register_verify)
                .middleware(Throttle::per_minute(30));
            route
                .post("/webauthn/login/options", passkeys::login_options)
                .middleware(Throttle::per_minute(30));
            route
                .post("/webauthn/login/options/saved", passkeys::login_options_saved)
                .middleware(Throttle::per_minute(5));
            route
                .post("/webauthn/login/verify", passkeys::login_verify)
                .middleware(Throttle::per_minute(30));
        });

        route
            .get("/login/link/{token}", login_links::show)
            .middleware(Throttle::per_minute(10));
        route
            .post("/login/link/{token}", login_links::store)
            .middleware(Throttle::per_minute(10));
        route.post("/logout", auth::logout);

        route.middleware(Authenticate).group(|route| {
            route.get("/dashboard", dashboard::show);

            route.get("/account", account::show);
            route.put("/account", account::update);
            route.post("/account/ssh-link-codes", account::create_ssh_link_code);
            route.delete("/ssh-keys/{ssh_key}", ssh_keys::destroy);

            route
                .post("/webauthn/passkeys/options", passkeys::add_options)
                .middleware(Throttle::per_minute(30));
            route
                .post("/webauthn/passkeys/verify", passkeys::add_verify)
                .middleware(Throttle::per_minute(30));
            route.delete("/passkeys/{passkey}", passkeys::destroy);

            route.get("/artifacts/{artifact}", manage_artifacts::show);
            route.put("/artifacts/{artifact}", manage_artifacts::update);
            route.delete("/artifacts/{artifact}", manage_artifacts::destroy);
            route.delete(
                "/artifacts/{artifact}/versions/{version}",
                manage_artifacts::destroy_version,
            );
            route.post("/artifacts/{artifact}/shares", artifact_shares::store);
            route.delete(
                "/artifacts/{artifact}/shares/{artifact_share}",
                artifact_shares::destroy,
            );

            route.delete("/agent-tokens/{agent_token}", agent_tokens::destroy);

            route
                .get("/activate", activations::index)
                .middleware(Throttle::per_minute(10));
            route
                .get("/activate/{code}", activations::show)
                .middleware(Throttle::per_minute(10));
            route
                .post("/activate", activations::redirect_to_code)
                .middleware(Throttle::per_minute(10));
            route
                .post("/activate/{code}", activations::store)
                .middleware(Throttle::per_minute(10));
        });

        route
            .fallback(async || laravel::abort(404))
            .without_middleware::<PreventRequestForgery>();
    });
}
