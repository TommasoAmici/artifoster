use laravel::model::update;
use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use crate::http::handlers::dashboard;
use crate::models::{Artifact, ArtifactFile, ArtifactShare, ArtifactVersion, User, Visibility};
use crate::support::artifacts::grant_url_for;

#[derive(Serialize)]
struct FileRow {
    path: String,
    size: i64,
    content_type: String,
}

#[derive(Serialize)]
struct VersionRow {
    version: i64,
    entry_point: String,
    current: bool,
    created_at: String,
}

#[derive(Serialize)]
struct ShareRow {
    id: u64,
    url: Option<String>,
    expires_at: Option<String>,
    created_at: String,
    last_used_at: Option<String>,
    expired: bool,
}

#[laravel::input(fills = Artifact)]
#[validate(authenticated)]
pub struct EditArtifact {
    #[validate(required, max_length(120))]
    title: String,
    #[validate(max_length(2000))]
    description: Option<String>,
    visibility: Visibility,
}

#[laravel::query]
pub struct OpenArtifact {
    version: Option<i64>,
}

pub async fn show(Authenticated(user): Authenticated<User>, Params(slug): Params<String>) -> laravel::Result<View> {
    let artifact = find_owned(&user, &slug).await?;

    let current = ArtifactVersion::first_where(
        ArtifactVersion::artifact_id.eq(artifact.id) & ArtifactVersion::version.eq(artifact.version),
    )
    .await?;

    let files = match &current {
        Some(version) => {
            ArtifactFile::query()
                .filter(ArtifactFile::artifact_version_id.eq(version.id))
                .order_by(ArtifactFile::path)
                .get()
                .await?
        }
        None => Vec::new(),
    };

    let versions = ArtifactVersion::query()
        .filter(ArtifactVersion::artifact_id.eq(artifact.id))
        .order_by(ArtifactVersion::version.desc())
        .get()
        .await?;

    let shares = ArtifactShare::query()
        .filter(ArtifactShare::artifact_id.eq(artifact.id))
        .order_by(ArtifactShare::created_at.desc())
        .get()
        .await?;

    let public_url = artifact.share_url();
    let open_url = format!("/artifacts/{}/open", artifact.slug);

    Ok(view(
        "artifacts.show",
        data! {
            artifact,
            files => files.iter().map(|file| FileRow {
                path: file.path.clone(),
                size: file.size,
                content_type: file.content_type.clone(),
            }).collect::<Vec<_>>(),
            versions => versions.iter().map(|version| VersionRow {
                version: version.version,
                entry_point: version.entry_point.clone(),
                current: version.version == artifact.version,
                created_at: version.created_at.to_string(),
            }).collect::<Vec<_>>(),
            shares => shares.iter().map(share_row).collect::<Vec<_>>(),
            public_url,
            open_url,
        },
    ))
}

fn share_row(share: &ArtifactShare) -> ShareRow {
    ShareRow {
        id: share.id,
        url: share.url().ok(),
        expires_at: share.expires_at.as_ref().map(ToString::to_string),
        created_at: share.created_at.to_string(),
        last_used_at: share.last_used_at.as_ref().map(ToString::to_string),
        expired: share.is_expired(),
    }
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(slug): Params<String>,
    Valid(input): Valid<EditArtifact>,
) -> laravel::Result<Redirect> {
    let mut artifact = find_owned(&user, &slug).await?;

    update!(artifact { ..input }).await?;

    Ok(Redirect::to(artifact.console_path()).with("status", "Artifact updated."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(slug): Params<String>,
) -> laravel::Result<Redirect> {
    let artifact = find_owned(&user, &slug).await?;

    artifact.delete().await?;

    Ok(redirect!(dashboard::show).with("status", "Artifact deleted."))
}

pub async fn open(
    Authenticated(user): Authenticated<User>,
    Params(slug): Params<String>,
    Query(query): Query<OpenArtifact>,
) -> laravel::Result<Redirect> {
    let artifact = find_owned(&user, &slug).await?;

    let path = match query.version {
        Some(version) => artifact.version_path(version),
        None => artifact.public_path(),
    };

    if artifact.is_private() {
        return Ok(Redirect::to(&grant_url_for(&artifact.sqid(), Some(&path))?));
    }

    let url = match query.version {
        Some(version) => artifact.version_url(version),
        None => artifact.share_url(),
    };

    Ok(Redirect::to(&url))
}

pub(crate) async fn find_owned(user: &User, slug: &str) -> laravel::Result<Artifact> {
    let Some(artifact) = Artifact::first_where(Artifact::user_id.eq(user.id) & Artifact::slug.eq(slug)).await? else {
        laravel::abort!(404);
    };

    Ok(artifact)
}
