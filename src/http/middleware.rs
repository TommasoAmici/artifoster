use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;

use crate::config::Artifacts;
use crate::config::artifacts::hostname;
use crate::models::User;

/// Stops console pages from being framed, which protects the approval page from
/// clickjacking by artifacts served from a sibling subdomain.
#[middleware]
pub async fn security_headers(request: Request, next: Next) -> Response {
    next.run(request)
        .await
        .with_header(
            "content-security-policy",
            "frame-ancestors 'none'; base-uri 'self'; form-action 'self'",
        )
        .with_header("x-frame-options", "DENY")
        .with_header("referrer-policy", "no-referrer")
        .with_header("x-content-type-options", "nosniff")
        .with_header("cross-origin-opener-policy", "same-origin")
}

#[middleware]
pub async fn share_user(request: Request, next: Next) -> laravel::Result<Response> {
    let user: Option<User> = request.user().await?;

    laravel::view::share("user", user);

    Ok(next.run(request).await)
}

/// Keeps artifact pages on their own origin, away from the console's session.
#[middleware]
pub async fn require_artifacts_origin(request: Request, next: Next) -> Response {
    let config = laravel::config();
    let artifacts = config.section::<Artifacts>();

    if !hostname(&request.host()).eq_ignore_ascii_case(artifacts.host()) {
        let current_origin = request.origin();
        let full_url = request.full_url();
        let path = full_url.strip_prefix(&current_origin).unwrap_or(request.path());
        let target = format!("{}{}", artifacts.origin(), path);

        return Redirect::to(&target).into_response();
    }

    next.run(request).await
}
