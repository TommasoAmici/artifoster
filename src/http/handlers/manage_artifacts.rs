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
    open_url: String,
    created_at: String,
}

#[derive(Serialize)]
struct ShareRow {
    id: u64,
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

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(slug): Params<String>,
    session: Session,
) -> laravel::Result<View> {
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

    let share_url = session.pull::<String>("share_url");
    let public_url = artifact.share_url();
    let open_url = if artifact.is_private() {
        grant_url_for(&artifact.public_id, Some(&artifact.public_path()))?
    } else {
        artifact.share_url()
    };
    let versions = versions
        .iter()
        .map(|version| version_row(&artifact, version))
        .collect::<laravel::Result<Vec<_>>>()?;

    Ok(view(
        "artifacts.show",
        data! {
            artifact,
            files => files.iter().map(|file| FileRow {
                path: file.path.clone(),
                size: file.size,
                content_type: file.content_type.clone(),
            }).collect::<Vec<_>>(),
            versions,
            shares => shares.iter().map(share_row).collect::<Vec<_>>(),
            share_url,
            public_url,
            open_url,
        },
    ))
}

fn version_row(artifact: &Artifact, version: &ArtifactVersion) -> laravel::Result<VersionRow> {
    let open_url = if artifact.is_private() {
        grant_url_for(&artifact.public_id, Some(&artifact.version_path(version.version)))?
    } else {
        artifact.version_url(version.version)
    };

    Ok(VersionRow {
        version: version.version,
        entry_point: version.entry_point.clone(),
        current: version.version == artifact.version,
        open_url,
        created_at: version.created_at.to_string(),
    })
}

fn share_row(share: &ArtifactShare) -> ShareRow {
    ShareRow {
        id: share.id,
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

pub async fn destroy_version(
    Authenticated(user): Authenticated<User>,
    Params((slug, version)): Params<(String, i64)>,
) -> laravel::Result<Redirect> {
    let artifact = find_owned(&user, &slug).await?;

    if version == artifact.version {
        laravel::abort!(409, "The current version cannot be deleted.");
    }

    let Some(old) = ArtifactVersion::first_where(
        ArtifactVersion::artifact_id.eq(artifact.id) & ArtifactVersion::version.eq(version),
    )
    .await?
    else {
        laravel::abort!(404);
    };

    old.delete().await?;

    Ok(Redirect::to(artifact.console_path()).with("status", "Version deleted."))
}

pub(crate) async fn find_owned(user: &User, slug: &str) -> laravel::Result<Artifact> {
    let Some(artifact) = Artifact::first_where(Artifact::user_id.eq(user.id) & Artifact::slug.eq(slug)).await? else {
        laravel::abort!(404);
    };

    Ok(artifact)
}
