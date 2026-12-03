use laravel::http::header;
use laravel::prelude::*;

const SKILL: &str = include_str!("../../../resources/skill.md");

pub async fn show() -> Response {
    let config = laravel::config();
    let markdown = SKILL.replace("%BASE_URL%", config.app.url.trim_end_matches('/'));

    Response::new(([(header::CONTENT_TYPE, "text/markdown; charset=utf-8")], markdown))
        .with_header("cache-control", "public, max-age=300")
}
