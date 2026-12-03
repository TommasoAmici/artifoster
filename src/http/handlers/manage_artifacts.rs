use laravel::model::update;
use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use crate::http::handlers::dashboard;
use crate::models::{Artifact, ArtifactFile, User, Visibility};
use crate::support::artifacts::grant_url;

#[derive(Serialize)]
struct FileRow {
    path: String,
    size: i64,
    content_type: String,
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

pub async fn show(Authenticated(user): Authenticated<User>, artifact: Artifact) -> laravel::Result<View> {
    authorize_owner(&user, &artifact)?;

    let files = ArtifactFile::query()
        .filter(ArtifactFile::artifact_id.eq(artifact.id))
        .order_by(ArtifactFile::path)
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
            public_url,
            open_url,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut artifact: Artifact,
    Valid(input): Valid<EditArtifact>,
) -> laravel::Result<Redirect> {
    authorize_owner(&user, &artifact)?;

    update!(artifact { ..input }).await?;

    Ok(redirect!(show, &artifact).with("status", "Artifact updated."))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, artifact: Artifact) -> laravel::Result<Redirect> {
    authorize_owner(&user, &artifact)?;

    artifact.delete().await?;

    Ok(redirect!(dashboard::show).with("status", "Artifact deleted."))
}

pub async fn open(Authenticated(user): Authenticated<User>, artifact: Artifact) -> laravel::Result<Redirect> {
    authorize_owner(&user, &artifact)?;

    if artifact.is_private() {
        return Ok(Redirect::to(&grant_url(&artifact.slug)?));
    }

    Ok(Redirect::to(artifact.share_url()))
}

fn authorize_owner(user: &User, artifact: &Artifact) -> laravel::Result<()> {
    if artifact.user_id != user.id {
        laravel::abort!(404);
    }

    Ok(())
}
