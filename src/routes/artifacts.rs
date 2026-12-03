use laravel::prelude::*;

use crate::http::handlers::artifact_serving;
use crate::http::middleware::require_artifacts_origin;

pub fn routes(route: &mut Router) {
    route.middleware(require_artifacts_origin).group(|route| {
        route.get("/_grant/{slug}", artifact_serving::grant);
        route.get("/a/{slug}", artifact_serving::entry);
        route.get("/a/{slug}/{*path}", artifact_serving::file);
    });
}
