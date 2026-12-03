use laravel::http::header;
use laravel::prelude::*;

const SKILL: &str = include_str!("../../../resources/skill.md");
const CLI: &str = include_str!("../../../scripts/artifoster-login.py");

pub async fn show() -> Response {
    let config = laravel::config();
    let markdown = SKILL.replace("%BASE_URL%", config.app.url.trim_end_matches('/'));

    Response::new(([(header::CONTENT_TYPE, "text/markdown; charset=utf-8")], markdown))
        .with_header("cache-control", "public, max-age=300")
}

pub async fn script() -> Response {
    Response::new((
        [
            (header::CONTENT_TYPE, "text/x-python; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"artifoster-login.py\"",
            ),
        ],
        CLI,
    ))
    .with_header("cache-control", "public, max-age=300")
}
