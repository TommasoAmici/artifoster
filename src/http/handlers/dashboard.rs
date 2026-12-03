use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use crate::models::{AgentToken, Artifact, User};
use crate::support::artifacts::grant_url_for;

#[derive(Serialize)]
struct ArtifactRow {
    slug: String,
    title: String,
    description: Option<String>,
    url: String,
    open_url: String,
    visibility: String,
    private: bool,
    updated_at: String,
}

#[derive(Serialize)]
struct TokenRow {
    id: u64,
    name: String,
    created_at: String,
    last_used_at: Option<String>,
}

#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<View> {
    let artifacts = Artifact::query()
        .filter(Artifact::user_id.eq(user.id))
        .order_by(Artifact::updated_at.desc())
        .get()
        .await?;

    let tokens = AgentToken::query()
        .filter(AgentToken::user_id.eq(user.id))
        .order_by(AgentToken::created_at.desc())
        .get()
        .await?;

    let artifacts = artifacts
        .iter()
        .map(artifact_row)
        .collect::<laravel::Result<Vec<_>>>()?;

    Ok(view(
        "dashboard",
        data! {
            artifacts,
            tokens => tokens.iter().map(token_row).collect::<Vec<_>>(),
        },
    ))
}

fn artifact_row(artifact: &Artifact) -> laravel::Result<ArtifactRow> {
    let open_url = if artifact.is_private() {
        grant_url_for(&artifact.public_id, Some(&artifact.public_path()))?
    } else {
        artifact.share_url()
    };

    Ok(ArtifactRow {
        slug: artifact.slug.clone(),
        title: artifact.title.clone(),
        description: artifact.description.clone(),
        url: artifact.share_url(),
        open_url,
        visibility: artifact.visibility.label().to_owned(),
        private: artifact.is_private(),
        updated_at: artifact.updated_at.to_string(),
    })
}

fn token_row(token: &AgentToken) -> TokenRow {
    TokenRow {
        id: token.id,
        name: token.name.clone(),
        created_at: token.created_at.to_string(),
        last_used_at: token.last_used_at.as_ref().map(ToString::to_string),
    }
}
