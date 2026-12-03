use laravel::prelude::*;

use crate::http::handlers::artifact_serving;
use crate::http::middleware::require_artifacts_origin;

pub fn routes(route: &mut Router) {
    route.middleware(require_artifacts_origin).group(|route| {
        route.get("/_grant/{sqid}", artifact_serving::grant);
        route.get("/_share/{token}", artifact_serving::shared);
        route.get("/a/{sqid}", artifact_serving::root);
        route.get("/a/{sqid}/{slug}", artifact_serving::entry);
        route.get("/a/{sqid}/{slug}/v/{version}", artifact_serving::versioned_entry);
        route.get("/a/{sqid}/{slug}/v/{version}/{*path}", artifact_serving::versioned_file);
        route.get("/a/{sqid}/{slug}/{*path}", artifact_serving::file);
    });
}
