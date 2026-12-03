use laravel::auth::Authenticate;
use laravel::http::middleware::{LimitBody, Throttle};
use laravel::prelude::*;
use serde_json::json;

use crate::http::guards::AgentTokens;
use crate::http::handlers::{agent_auth, artifacts, ssh_auth};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route
        .post("/agent/login", agent_auth::start)
        .middleware(Throttle::per_minute(20));
    route
        .post("/agent/login/token", agent_auth::token)
        .middleware(Throttle::per_minute(60));

    route
        .post("/ssh/challenges", ssh_auth::start)
        .middleware(Throttle::per_minute(20));
    route
        .post("/ssh/login", ssh_auth::login)
        .middleware(Throttle::per_minute(30));
    route
        .post("/ssh/keys/link", ssh_auth::link)
        .middleware(Throttle::per_minute(30));

    route.middleware(Authenticate::via::<AgentTokens>()).group(|route| {
        route.get("/artifacts", artifacts::index);
        route
            .post("/artifacts", artifacts::store)
            .middleware(LimitBody::megabytes(8));
        route.get("/artifacts/{artifact}", artifacts::show);
        route
            .put("/artifacts/{artifact}", artifacts::update)
            .middleware(LimitBody::megabytes(8));
        route.delete("/artifacts/{artifact}", artifacts::destroy);
    });

    route.fallback(async || laravel::abort(404));
}
