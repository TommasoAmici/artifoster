use laravel::cookie::{Cookie, SameSite};
use laravel::http::header;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::ToSpan;

use crate::config::Artifacts;
use crate::models::{Artifact, ArtifactFile, ArtifactShare, Visibility};
use crate::support::artifacts::{
    access_cookie_is_valid, access_cookie_share_id, access_cookie_value, decode_sqid, grant_is_valid, normalize_path,
    share_access_cookie_value,
};

const ACCESS_COOKIE: &str = "af_access";

#[laravel::query]
pub struct GrantQuery {
    grant: String,
}

pub async fn grant(Params(sqid): Params<String>, Query(query): Query<GrantQuery>) -> laravel::Result<Redirect> {
    let artifact = find(&sqid).await?;

    if !grant_is_valid(&sqid, &query.grant) {
        laravel::abort!(403);
    }

    let value = access_cookie_value(&sqid)?;
    let config = laravel::config();
    let artifacts = config.section::<Artifacts>();
    let cookie = Cookie::new(ACCESS_COOKIE, value)
        .path(format!("/a/{sqid}"))
        .http_only(true)
        .same_site(SameSite::Lax)
        .max_age(12.hours())
        .secure(artifacts.is_secure());

    Ok(Redirect::to(artifact.public_path()).with_cookie(cookie))
}

pub async fn shared(Params(token): Params<String>) -> laravel::Result<Redirect> {
    let Some(mut share) = ArtifactShare::find_by_token(&token).await? else {
        laravel::abort!(404);
    };

    if !share.is_active() {
        laravel::abort!(404);
    }

    let Some(artifact) = Artifact::find(share.artifact_id).await? else {
        laravel::abort!(404);
    };

    let sqid = artifact.sqid();
    let expires = share.access_expires_at();
    let value = share_access_cookie_value(&sqid, share.id, expires)?;
    let config = laravel::config();
    let artifacts = config.section::<Artifacts>();
    let cookie = Cookie::new(ACCESS_COOKIE, value)
        .path(format!("/a/{sqid}"))
        .http_only(true)
        .same_site(SameSite::Lax)
        .expires(expires)
        .secure(artifacts.is_secure());

    update!(share {
        last_used_at: Some(laravel::now())
    })
    .await?;

    Ok(Redirect::to(artifact.public_path())
        .with_header("cache-control", "no-store")
        .with_header("referrer-policy", "no-referrer")
        .with_cookie(cookie))
}

pub async fn root(Params(sqid): Params<String>) -> laravel::Result<Redirect> {
    let artifact = find(&sqid).await?;

    Ok(Redirect::to(artifact.public_path()).permanent())
}

pub async fn entry(Params((sqid, slug)): Params<(String, String)>, request: Request) -> laravel::Result<Response> {
    let artifact = find(&sqid).await?;

    if slug != artifact.slug || !request.path().ends_with('/') {
        return Ok(Redirect::to(artifact.public_path()).permanent().into_response());
    }

    serve(&artifact, None, &request).await
}

pub async fn file(
    Params((sqid, _, path)): Params<(String, String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    let artifact = find(&sqid).await?;

    serve(&artifact, Some(&path), &request).await
}

async fn find(sqid: &str) -> laravel::Result<Artifact> {
    let Some(id) = decode_sqid(sqid) else {
        laravel::abort!(404);
    };

    let Some(artifact) = Artifact::find(id).await? else {
        laravel::abort!(404);
    };

    Ok(artifact)
}

async fn serve(artifact: &Artifact, requested: Option<&str>, request: &Request) -> laravel::Result<Response> {
    if !has_access(artifact, request).await? {
        laravel::abort!(404);
    }

    let path = match requested {
        Some(requested) => match normalize_path(requested) {
            Some(path) => path,
            None => laravel::abort!(404),
        },
        None => artifact.entry_point.clone(),
    };

    let Some(file) = find_file(artifact, &path).await? else {
        // Extension-less paths fall back to the entry point so small client-side routers work.
        if !path.contains('.')
            && let Some(entry) = find_file(artifact, &artifact.entry_point).await?
        {
            return Ok(render(artifact, entry));
        }

        laravel::abort!(404);
    };

    Ok(render(artifact, file))
}

async fn find_file(artifact: &Artifact, path: &str) -> laravel::Result<Option<ArtifactFile>> {
    let mut candidates = vec![path.to_owned()];

    if path.ends_with('/') || path.is_empty() {
        candidates.push(format!("{path}index.html"));
    } else if !path.contains('.') {
        candidates.push(format!("{path}/index.html"));
    }

    for candidate in candidates {
        if let Some(file) =
            ArtifactFile::first_where(ArtifactFile::artifact_id.eq(artifact.id) & ArtifactFile::path.eq(&candidate))
                .await?
        {
            return Ok(Some(file));
        }
    }

    Ok(None)
}

async fn has_access(artifact: &Artifact, request: &Request) -> laravel::Result<bool> {
    if artifact.visibility != Visibility::Private {
        return Ok(true);
    }

    let Some(value) = request.cookie(ACCESS_COOKIE) else {
        return Ok(false);
    };

    let sqid = artifact.sqid();

    if access_cookie_is_valid(&sqid, &value) {
        return Ok(true);
    }

    let Some(share_id) = access_cookie_share_id(&sqid, &value) else {
        return Ok(false);
    };

    let share =
        ArtifactShare::first_where(ArtifactShare::id.eq(share_id) & ArtifactShare::artifact_id.eq(artifact.id)).await?;

    Ok(share.is_some_and(|share| share.is_active()))
}

fn render(artifact: &Artifact, file: ArtifactFile) -> Response {
    let mut response = Response::new(([(header::CONTENT_TYPE, file.content_type.clone())], file.content));
    response = response
        .with_header("x-content-type-options", "nosniff")
        .with_header("referrer-policy", "no-referrer");

    response = if artifact.visibility == Visibility::Private {
        response.with_header("cache-control", "private, no-store")
    } else if file.content_type.starts_with("text/html") {
        response.with_header("cache-control", "public, max-age=0, must-revalidate")
    } else {
        response.with_header("cache-control", "public, max-age=300")
    };

    if artifact.visibility != Visibility::Public {
        response = response.with_header("x-robots-tag", "noindex");
    }

    response
}
