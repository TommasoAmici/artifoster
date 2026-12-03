use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{activations, agent_tokens, auth, dashboard, manage_artifacts, skill, welcome};
use crate::http::middleware::share_user;

pub fn routes(route: &mut Router) {
    route.middleware(share_user).group(|route| {
        route.get("/", welcome::show);
        route.get("/skill.md", skill::show);

        route.middleware(RedirectIfAuthenticated).group(|route| {
            route.get("/login", auth::show_login);
            route.get("/auth/{provider}/redirect", auth::redirect);
            route.get("/auth/{provider}/callback", auth::callback);
        });

        route.post("/login/dev", auth::dev_login);
        route.post("/logout", auth::logout);

        route.middleware(Authenticate).group(|route| {
            route.get("/dashboard", dashboard::show);

            route.get("/artifacts/{artifact}", manage_artifacts::show);
            route.put("/artifacts/{artifact}", manage_artifacts::update);
            route.delete("/artifacts/{artifact}", manage_artifacts::destroy);
            route.get("/artifacts/{artifact}/open", manage_artifacts::open);

            route.delete("/agent-tokens/{agent_token}", agent_tokens::destroy);

            route.get("/activate", activations::index);
            route.get("/activate/{code}", activations::show);
            route.post("/activate", activations::redirect_to_code);
            route.post("/activate/{code}", activations::store);
        });

        route
            .fallback(async || laravel::abort(404))
            .without_middleware::<PreventRequestForgery>();
    });
}
