use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Artifact, ArtifactFile, ArtifactVersion, User, Visibility};
use crate::support::artifacts::{generate_public_id, slug_from_title};

pub struct PublishFile {
    pub path: String,
    pub content: Vec<u8>,
    pub content_type: String,
}

pub struct Publish {
    pub title: Option<String>,
    pub description: Option<String>,
    pub visibility: Option<Visibility>,
    pub entry_point: Option<String>,
    pub files: Option<Vec<PublishFile>>,
}

#[derive(Clone, Copy)]
pub enum PublishMode {
    Create,
    Upsert,
}

pub struct Published {
    pub artifact: Artifact,
    pub created: bool,
}

pub async fn publish(
    user: &User,
    mode: PublishMode,
    requested_slug: Option<&str>,
    input: Publish,
) -> laravel::Result<Published> {
    let requested_slug = match mode {
        PublishMode::Upsert => Some(requested_slug.or_abort(400)?),
        PublishMode::Create => requested_slug,
    };

    let existing = match requested_slug {
        Some(slug) => Artifact::first_where(Artifact::user_id.eq(user.id) & Artifact::slug.eq(slug)).await?,
        None => None,
    };

    let created = existing.is_none();
    let slug = match (requested_slug, &existing) {
        (Some(slug), _) => slug.to_owned(),
        (None, _) => next_available_slug(user.id, input.title.as_deref().unwrap_or("Artifact")).await?,
    };

    if !created && matches!(mode, PublishMode::Create) {
        laravel::abort!(
            409,
            "You already have an artifact with that slug. Use PUT to publish a new version."
        );
    }

    let title = match (&input.title, &existing) {
        (Some(title), _) => title.clone(),
        (None, Some(artifact)) => artifact.title.clone(),
        (None, None) => invalid!(title => "Give the artifact a title."),
    };

    let description = input
        .description
        .or_else(|| existing.as_ref().and_then(|artifact| artifact.description.clone()));
    let visibility = input
        .visibility
        .or_else(|| existing.as_ref().map(|artifact| artifact.visibility))
        .unwrap_or(Visibility::Unlisted);
    let entry_point = input
        .entry_point
        .or_else(|| existing.as_ref().map(|artifact| artifact.entry_point.clone()))
        .unwrap_or_else(|| "index.html".to_owned());

    let replacement_files = input.files;
    let replaces_files = match (&replacement_files, &existing) {
        (Some(files), _) if files.is_empty() => invalid!(files => "An artifact needs at least one file."),
        (Some(_), _) => true,
        (None, Some(_)) => false,
        (None, None) => invalid!(files => "An artifact needs at least one file."),
    };

    if replaces_files
        && !replacement_files
            .as_ref()
            .is_some_and(|files| files.iter().any(|file| file.path == entry_point))
    {
        invalid!(entry_point => "The entry point must name one of the artifact's files.");
    }

    if !replaces_files && let Some(artifact) = &existing {
        let Some(version) = current_version(artifact).await? else {
            invalid!(entry_point => "The entry point must name one of the artifact's files.");
        };

        let exists = ArtifactFile::query()
            .filter(ArtifactFile::artifact_version_id.eq(version.id) & ArtifactFile::path.eq(&entry_point))
            .exists()
            .await?;

        if !exists {
            invalid!(entry_point => "The entry point must name one of the artifact's files.");
        }
    }

    let artifact = db::transaction(async |_| match existing {
        Some(mut artifact) => {
            match replacement_files {
                Some(files) => {
                    let version = artifact.version + 1;
                    let stored = create!(ArtifactVersion {
                        artifact_id: artifact.id,
                        version,
                        entry_point: &entry_point,
                    })
                    .await?;

                    store_files(artifact.id, stored.id, files).await?;

                    update!(artifact {
                        title,
                        description,
                        visibility,
                        entry_point,
                        version,
                    })
                    .await?;
                }
                None => {
                    if let Some(mut current) = current_version(&artifact).await?
                        && current.entry_point != entry_point
                    {
                        update!(current {
                            entry_point: &entry_point
                        })
                        .await?;
                    }

                    update!(artifact {
                        title,
                        description,
                        visibility,
                        entry_point,
                    })
                    .await?;
                }
            }

            Ok(artifact)
        }
        None => {
            let artifact = create!(Artifact {
                public_id: generate_public_id(),
                slug: &slug,
                title,
                description,
                visibility,
                entry_point: &entry_point,
                version: 1,
                user,
            })
            .await?;

            let version = create!(ArtifactVersion {
                artifact_id: artifact.id,
                version: 1,
                entry_point: &entry_point,
            })
            .await?;

            if let Some(files) = replacement_files {
                store_files(artifact.id, version.id, files).await?;
            }

            Ok(artifact)
        }
    })
    .await?;

    Ok(Published { artifact, created })
}

async fn current_version(artifact: &Artifact) -> laravel::Result<Option<ArtifactVersion>> {
    ArtifactVersion::first_where(
        ArtifactVersion::artifact_id.eq(artifact.id) & ArtifactVersion::version.eq(artifact.version),
    )
    .await
}

async fn store_files(artifact_id: u64, version_id: u64, files: Vec<PublishFile>) -> laravel::Result<()> {
    for file in files {
        let size = file.content.len() as i64;

        create!(ArtifactFile {
            artifact_id,
            artifact_version_id: version_id,
            path: &file.path,
            content: file.content,
            content_type: &file.content_type,
            size,
        })
        .await?;
    }

    Ok(())
}

async fn next_available_slug(user_id: u64, title: &str) -> laravel::Result<String> {
    let base = slug_from_title(title);

    for attempt in 1..=100 {
        let slug = if attempt == 1 {
            base.clone()
        } else {
            format!("{base}-{attempt}")
        };

        if Artifact::first_where(Artifact::user_id.eq(user_id) & Artifact::slug.eq(&slug))
            .await?
            .is_none()
        {
            return Ok(slug);
        }
    }

    loop {
        let slug = format!("{base}-{}", laravel::str::random(6).to_lowercase());

        if Artifact::first_where(Artifact::user_id.eq(user_id) & Artifact::slug.eq(&slug))
            .await?
            .is_none()
        {
            return Ok(slug);
        }
    }
}
