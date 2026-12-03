use laravel::model::create;
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::http::handlers::manage_artifacts;
use crate::models::{ArtifactShare, User};
use crate::support::artifacts::share_url;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
enum ShareLifetime {
    OneDay,
    SevenDays,
    ThirtyDays,
    Never,
}

impl ShareLifetime {
    fn expires_at(self) -> Option<Timestamp> {
        match self {
            Self::OneDay => Some(laravel::now().plus(1.day()).timestamp()),
            Self::SevenDays => Some(laravel::now().plus(7.days()).timestamp()),
            Self::ThirtyDays => Some(laravel::now().plus(30.days()).timestamp()),
            Self::Never => None,
        }
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewArtifactShare {
    #[validate(required)]
    lifetime: ShareLifetime,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(slug): Params<String>,
    Valid(input): Valid<NewArtifactShare>,
) -> laravel::Result<Redirect> {
    let artifact = manage_artifacts::find_owned(&user, &slug).await?;
    let token = ArtifactShare::generate();
    let url = share_url(&token);

    create!(ArtifactShare {
        artifact_id: artifact.id,
        token_hash: ArtifactShare::hash(&token),
        expires_at: input.lifetime.expires_at(),
    })
    .await?;

    Ok(Redirect::to(artifact.console_path())
        .with("status", "Share link created. Copy it now; it is not shown again.")
        .with("share_url", url))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params((slug, share_id)): Params<(String, u64)>,
) -> laravel::Result<Redirect> {
    let artifact = manage_artifacts::find_owned(&user, &slug).await?;

    let Some(share) =
        ArtifactShare::first_where(ArtifactShare::id.eq(share_id) & ArtifactShare::artifact_id.eq(artifact.id)).await?
    else {
        laravel::abort!(404);
    };

    share.delete().await?;

    Ok(Redirect::to(artifact.console_path()).with("status", "Share link revoked."))
}
