use std::collections::HashSet;

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use laravel::http::NoContent;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::actions::artifacts::{self, Publish, PublishFile, PublishMode};
use crate::config::Artifacts;
use crate::models::{Artifact, ArtifactFile, ArtifactVersion, User, Visibility};
use crate::support::artifacts::{content_type_for, normalize_path, normalize_slug};

#[derive(Deserialize)]
struct PublishRequest {
    #[serde(default)]
    slug: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    visibility: Option<Visibility>,
    #[serde(default)]
    entry_point: Option<String>,
    #[serde(default)]
    files: Option<Vec<FileRequest>>,
}

#[derive(Deserialize)]
struct FileRequest {
    path: String,
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    content_base64: Option<String>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let artifacts = Artifact::query()
        .filter(Artifact::user_id.eq(user.id))
        .order_by(Artifact::updated_at.desc())
        .get()
        .await?;

    Ok(Json(json!({
        "artifacts": artifacts.iter().map(|artifact| artifact_json(artifact, &[], false)).collect::<Vec<_>>(),
    })))
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(slug): Params<String>,
) -> laravel::Result<Json<Value>> {
    let artifact = find_owned(&user, &slug).await?;
    let files = artifact_files(&artifact).await?;
    let versions = ArtifactVersion::query()
        .filter(ArtifactVersion::artifact_id.eq(artifact.id))
        .order_by(ArtifactVersion::version.desc())
        .get()
        .await?;

    let mut payload = artifact_json(&artifact, &files, true);
    payload["versions"] = versions
        .iter()
        .map(|version| version_json(&artifact, version))
        .collect::<Vec<_>>()
        .into();

    Ok(Json(payload))
}

pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let (slug, publish) = parse_publish(request)?;

    let published = artifacts::publish(&user, PublishMode::Create, slug.as_deref(), publish).await?;

    respond(published.artifact, published.created).await
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(slug): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    let Some(slug) = normalize_slug(&slug) else {
        laravel::abort!(404);
    };

    let (_, publish) = parse_publish(request)?;

    let published = artifacts::publish(&user, PublishMode::Upsert, Some(&slug), publish).await?;

    respond(published.artifact, published.created).await
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(slug): Params<String>,
) -> laravel::Result<NoContent> {
    let artifact = find_owned(&user, &slug).await?;

    artifact.delete().await?;

    Ok(NoContent)
}

async fn respond(artifact: Artifact, created: bool) -> laravel::Result<Response> {
    let files = artifact_files(&artifact).await?;
    let payload = artifact_json(&artifact, &files, true);
    let location = artifact.share_url();

    let response = if created {
        Response::new((StatusCode::CREATED, Json(payload)))
    } else {
        Response::new(Json(payload))
    };

    Ok(response.with_header("location", location))
}

async fn find_owned(user: &User, slug: &str) -> laravel::Result<Artifact> {
    let Some(artifact) = Artifact::first_where(Artifact::user_id.eq(user.id) & Artifact::slug.eq(slug)).await? else {
        laravel::abort!(404);
    };

    Ok(artifact)
}

async fn artifact_files(artifact: &Artifact) -> laravel::Result<Vec<ArtifactFile>> {
    let Some(version) = ArtifactVersion::first_where(
        ArtifactVersion::artifact_id.eq(artifact.id) & ArtifactVersion::version.eq(artifact.version),
    )
    .await?
    else {
        return Ok(Vec::new());
    };

    ArtifactFile::query()
        .filter(ArtifactFile::artifact_version_id.eq(version.id))
        .order_by(ArtifactFile::path)
        .get()
        .await
}

fn version_json(artifact: &Artifact, version: &ArtifactVersion) -> Value {
    json!({
        "version": version.version,
        "url": artifact.version_url(version.version),
        "entry_point": version.entry_point,
        "current": version.version == artifact.version,
        "created_at": version.created_at,
    })
}

fn artifact_json(artifact: &Artifact, files: &[ArtifactFile], include_content: bool) -> Value {
    json!({
        "id": artifact.id,
        "public_id": artifact.public_id,
        "sqid": artifact.sqid(),
        "slug": artifact.slug,
        "title": artifact.title,
        "description": artifact.description,
        "visibility": artifact.visibility,
        "entry_point": artifact.entry_point,
        "version": artifact.version,
        "url": artifact.share_url(),
        "version_url": artifact.version_url(artifact.version),
        "created_at": artifact.created_at,
        "updated_at": artifact.updated_at,
        "files": files.iter().map(|file| file_json(file, include_content)).collect::<Vec<_>>(),
    })
}

fn file_json(file: &ArtifactFile, include_content: bool) -> Value {
    let mut value = json!({
        "path": file.path,
        "size": file.size,
        "content_type": file.content_type,
    });

    if include_content {
        if let Ok(text) = std::str::from_utf8(&file.content) {
            value["content"] = Value::String(text.to_owned());
        } else {
            value["content_base64"] = Value::String(STANDARD.encode(&file.content));
        }
    }

    value
}

fn parse_publish(request: Request) -> laravel::Result<(Option<String>, Publish)> {
    let body = request.content().or_abort(400)?;
    let input: PublishRequest =
        serde_json::from_slice(body).map_err(|error| laravel::abort_with(400, format!("Invalid JSON: {error}")))?;

    let config = laravel::config();
    let limits = config.section::<Artifacts>();

    let slug = match input.slug {
        Some(slug) => match normalize_slug(&slug) {
            Some(slug) => Some(slug),
            None => invalid!(slug => "Use lowercase letters, numbers and dashes."),
        },
        None => None,
    };

    let title = input
        .title
        .map(|title| title.trim().to_owned())
        .filter(|title| !title.is_empty());

    if let Some(title) = &title
        && title.chars().count() > 120
    {
        invalid!(title => "Titles may be at most 120 characters.");
    }

    let description = input
        .description
        .map(|description| description.trim().to_owned())
        .filter(|description| !description.is_empty());

    if let Some(description) = &description
        && description.chars().count() > 2_000
    {
        invalid!(description => "Descriptions may be at most 2,000 characters.");
    }

    let entry_point = match input.entry_point {
        Some(path) => match normalize_path(&path) {
            Some(path) => Some(path),
            None => invalid!(entry_point => "Use a relative path inside the artifact."),
        },
        None => None,
    };

    let files = input
        .files
        .map(|files| prepare_files(files, limits.max_files, limits.max_bytes))
        .transpose()?;

    Ok((
        slug,
        Publish {
            title,
            description,
            visibility: input.visibility,
            entry_point,
            files,
        },
    ))
}

fn prepare_files(files: Vec<FileRequest>, max_files: usize, max_bytes: usize) -> laravel::Result<Vec<PublishFile>> {
    if files.is_empty() {
        invalid!(files => "An artifact needs at least one file.");
    }

    if files.len() > max_files {
        invalid!(files => format!("An artifact may have at most {max_files} files."));
    }

    let mut paths = HashSet::new();
    let mut total = 0usize;
    let mut prepared = Vec::with_capacity(files.len());

    for (index, file) in files.into_iter().enumerate() {
        let number = index + 1;

        let Some(path) = normalize_path(&file.path) else {
            invalid!(files => format!("File {number} has an unsafe or empty path."));
        };

        if !paths.insert(path.clone()) {
            invalid!(files => format!("File {number} repeats the path `{path}`."));
        }

        let content = match (file.content, file.content_base64) {
            (Some(text), None) => text.into_bytes(),
            (None, Some(encoded)) => match decode_base64(&encoded) {
                Some(content) => content,
                None => invalid!(files => format!("File {number} is not valid base64.")),
            },
            (None, None) => Vec::new(),
            (Some(_), Some(_)) => {
                invalid!(files => format!("File {number} sets both `content` and `content_base64`."));
            }
        };

        total += content.len();

        if total > max_bytes {
            invalid!(files => format!("The artifact is larger than the {} MB limit.", max_bytes / 1_048_576));
        }

        prepared.push(PublishFile {
            content_type: content_type_for(&path),
            path,
            content,
        });
    }

    Ok(prepared)
}

fn decode_base64(encoded: &str) -> Option<Vec<u8>> {
    [&STANDARD, &STANDARD_NO_PAD, &URL_SAFE, &URL_SAFE_NO_PAD]
        .into_iter()
        .find_map(|engine| engine.decode(encoded).ok())
}
