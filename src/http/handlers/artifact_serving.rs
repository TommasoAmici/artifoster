use laravel::http::header;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::{Artifact, ArtifactFile, ArtifactShare, ArtifactVersion, Visibility};
use crate::support::artifacts::{encode_token, grant_identifier, grant_is_valid, normalize_path};

#[laravel::query]
pub struct GrantQuery {
    grant: String,
    next: Option<String>,
}

pub async fn grant(Params(public_id): Params<String>, Query(query): Query<GrantQuery>) -> laravel::Result<Redirect> {
    let artifact = find(&public_id).await?;

    if !grant_is_valid(&public_id, &query.grant) {
        laravel::abort!(403);
    }

    let token = encode_token(&query.grant);
    let prefix = format!("/_p/{token}/");
    let target = query
        .next
        .filter(|next| next.starts_with(&prefix))
        .unwrap_or_else(|| format!("{prefix}{}/", artifact.slug));

    Ok(redirect_to_artifact(&target))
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

    update!(share {
        last_used_at: Some(laravel::now())
    })
    .await?;

    let target = private_path(&token, &artifact.slug);

    Ok(redirect_to_artifact(&target))
}

pub async fn private_entry(
    Params((token, slug)): Params<(String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    let artifact = find_by_token(&token).await?;

    if slug != artifact.slug {
        laravel::abort!(404);
    }

    if !request.path().ends_with('/') {
        return Ok(Redirect::to(&private_path(&token, &artifact.slug))
            .permanent()
            .into_response());
    }

    let version = latest_version(&artifact).await?;

    serve(&artifact, &version, false, None, &request).await
}

pub async fn private_versioned_entry(
    Params((token, slug, version)): Params<(String, String, i64)>,
    request: Request,
) -> laravel::Result<Response> {
    let artifact = find_by_token(&token).await?;
    let artifact_version = find_version(&artifact, version).await?;

    if slug != artifact.slug {
        laravel::abort!(404);
    }

    if !request.path().ends_with('/') {
        return Ok(Redirect::to(&private_version_path(&token, &artifact.slug, version))
            .permanent()
            .into_response());
    }

    serve(&artifact, &artifact_version, true, None, &request).await
}

pub async fn private_file(
    Params((token, slug, path)): Params<(String, String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    let artifact = find_by_token(&token).await?;

    if slug != artifact.slug {
        laravel::abort!(404);
    }

    let version = latest_version(&artifact).await?;

    serve(&artifact, &version, false, Some(&path), &request).await
}

pub async fn private_versioned_file(
    Params((token, slug, version, path)): Params<(String, String, i64, String)>,
    request: Request,
) -> laravel::Result<Response> {
    let artifact = find_by_token(&token).await?;

    if slug != artifact.slug {
        laravel::abort!(404);
    }

    let artifact_version = find_version(&artifact, version).await?;

    serve(&artifact, &artifact_version, true, Some(&path), &request).await
}

pub async fn entry(Params((public_id, slug)): Params<(String, String)>, request: Request) -> laravel::Result<Response> {
    let artifact = find_public(&public_id).await?;

    if slug != artifact.slug {
        laravel::abort!(404);
    }

    if !request.path().ends_with('/') {
        return Ok(Redirect::to(&artifact.public_path()).permanent().into_response());
    }

    let version = latest_version(&artifact).await?;

    serve(&artifact, &version, false, None, &request).await
}

pub async fn versioned_entry(
    Params((public_id, slug, version)): Params<(String, String, i64)>,
    request: Request,
) -> laravel::Result<Response> {
    let artifact = find_public(&public_id).await?;
    let artifact_version = find_version(&artifact, version).await?;

    if slug != artifact.slug {
        laravel::abort!(404);
    }

    if !request.path().ends_with('/') {
        return Ok(Redirect::to(&artifact.version_path(version))
            .permanent()
            .into_response());
    }

    serve(&artifact, &artifact_version, true, None, &request).await
}

pub async fn file(
    Params((public_id, slug, path)): Params<(String, String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    let artifact = find_public(&public_id).await?;

    if slug != artifact.slug {
        laravel::abort!(404);
    }

    let version = latest_version(&artifact).await?;

    serve(&artifact, &version, false, Some(&path), &request).await
}

pub async fn versioned_file(
    Params((public_id, slug, version, path)): Params<(String, String, i64, String)>,
    request: Request,
) -> laravel::Result<Response> {
    let artifact = find_public(&public_id).await?;

    if slug != artifact.slug {
        laravel::abort!(404);
    }

    let artifact_version = find_version(&artifact, version).await?;

    serve(&artifact, &artifact_version, true, Some(&path), &request).await
}

fn redirect_to_artifact(target: &str) -> Redirect {
    Redirect::to(target)
        .with_header("cache-control", "no-store")
        .with_header("referrer-policy", "no-referrer")
}

fn private_path(token: &str, slug: &str) -> String {
    format!("/_p/{}/{slug}/", encode_token(token))
}

fn private_version_path(token: &str, slug: &str, version: i64) -> String {
    format!("/_p/{}/{slug}/v/{version}/", encode_token(token))
}

async fn find_public(public_id: &str) -> laravel::Result<Artifact> {
    let artifact = find(public_id).await?;

    if artifact.visibility == Visibility::Private {
        laravel::abort!(404);
    }

    Ok(artifact)
}

async fn find(public_id: &str) -> laravel::Result<Artifact> {
    let Some(artifact) = Artifact::first_where(Artifact::public_id.eq(public_id)).await? else {
        laravel::abort!(404);
    };

    Ok(artifact)
}

async fn find_by_token(token: &str) -> laravel::Result<Artifact> {
    if let Some(public_id) = grant_identifier(token) {
        return find(&public_id).await;
    }

    let Some(share) = ArtifactShare::find_by_token(token).await? else {
        laravel::abort!(404);
    };

    if !share.is_active() {
        laravel::abort!(404);
    }

    let Some(artifact) = Artifact::find(share.artifact_id).await? else {
        laravel::abort!(404);
    };

    Ok(artifact)
}

async fn latest_version(artifact: &Artifact) -> laravel::Result<ArtifactVersion> {
    find_version(artifact, artifact.version).await
}

async fn find_version(artifact: &Artifact, version: i64) -> laravel::Result<ArtifactVersion> {
    let Some(found) = ArtifactVersion::first_where(
        ArtifactVersion::artifact_id.eq(artifact.id) & ArtifactVersion::version.eq(version),
    )
    .await?
    else {
        laravel::abort!(404);
    };

    Ok(found)
}

async fn serve(
    artifact: &Artifact,
    version: &ArtifactVersion,
    versioned: bool,
    requested: Option<&str>,
    _request: &Request,
) -> laravel::Result<Response> {
    let path = match requested {
        Some(requested) => match normalize_path(requested) {
            Some(path) => path,
            None => laravel::abort!(404),
        },
        None => version.entry_point.clone(),
    };

    let Some(file) = find_file(version, &path).await? else {
        // Extension-less paths fall back to the entry point so small client-side routers work.
        if !path.contains('.')
            && let Some(entry) = find_file(version, &version.entry_point).await?
        {
            return Ok(render(artifact, entry, versioned));
        }

        laravel::abort!(404);
    };

    Ok(render(artifact, file, versioned))
}

async fn find_file(version: &ArtifactVersion, path: &str) -> laravel::Result<Option<ArtifactFile>> {
    let mut candidates = vec![path.to_owned()];

    if path.ends_with('/') || path.is_empty() {
        candidates.push(format!("{path}index.html"));
    } else if !path.contains('.') {
        candidates.push(format!("{path}/index.html"));
    }

    for candidate in candidates {
        if let Some(file) = ArtifactFile::first_where(
            ArtifactFile::artifact_version_id.eq(version.id) & ArtifactFile::path.eq(&candidate),
        )
        .await?
        {
            return Ok(Some(file));
        }
    }

    Ok(None)
}

fn render(artifact: &Artifact, file: ArtifactFile, versioned: bool) -> Response {
    let mut response = Response::new(([(header::CONTENT_TYPE, file.content_type.clone())], file.content));
    response = response
        .with_header("x-content-type-options", "nosniff")
        .with_header("referrer-policy", "no-referrer");

    response = if artifact.visibility == Visibility::Private {
        response.with_header("cache-control", "private, no-store")
    } else if versioned && artifact.visibility == Visibility::Unlisted {
        response.with_header("cache-control", "private, no-store")
    } else if versioned {
        response.with_header("cache-control", "public, max-age=31536000, immutable")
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
