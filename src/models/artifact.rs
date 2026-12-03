use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::config::Artifacts;
use crate::models::{ArtifactVersion, User};
use crate::support::artifacts::{encode_sqid, generate_public_id};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    /// Anyone with the link may view it, and search engines may index it.
    Public,
    /// Anyone with the link may view it, but search engines should not index it.
    Unlisted,
    /// Only the owner may view it, through a short-lived grant from the console.
    Private,
}

impl Visibility {
    pub fn is_anonymous(self) -> bool {
        !matches!(self, Self::Private)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Public => "Public",
            Self::Unlisted => "Unlisted",
            Self::Private => "Private",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Public => "Anyone with the link can open it.",
            Self::Unlisted => "Only people with the link can open it.",
            Self::Private => "Only you, or someone with a share link, can open it.",
        }
    }
}

#[model]
pub struct Artifact {
    pub id: u64,
    pub user_id: u64,
    pub public_id: String,
    pub slug: String,
    pub title: String,
    pub description: Option<String>,
    pub visibility: Visibility,
    pub entry_point: String,
    pub version: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[has_many]
    pub versions: HasMany<ArtifactVersion>,
}

impl Artifact {
    pub fn sqid(&self) -> String {
        encode_sqid(self.id)
    }

    pub fn share_url(&self) -> String {
        let config = laravel::config();
        let artifacts = config.section::<Artifacts>();

        format!("{}{}", artifacts.origin(), self.public_path())
    }

    pub fn public_path(&self) -> String {
        format!("/a/{}/{}/", self.sqid(), self.slug)
    }

    pub fn version_path(&self, version: i64) -> String {
        format!("/a/{}/{}/v/{version}/", self.sqid(), self.slug)
    }

    pub fn version_url(&self, version: i64) -> String {
        let config = laravel::config();
        let artifacts = config.section::<Artifacts>();

        format!("{}{}", artifacts.origin(), self.version_path(version))
    }

    pub fn console_path(&self) -> String {
        format!("/artifacts/{}", self.slug)
    }

    pub fn is_private(&self) -> bool {
        self.visibility == Visibility::Private
    }
}

pub struct ArtifactPolicy;

#[policy]
impl ArtifactPolicy {
    pub fn update(user: &User, artifact: &Artifact) -> bool {
        user.id == artifact.user_id
    }

    pub fn delete(user: &User, artifact: &Artifact) -> bool {
        user.id == artifact.user_id
    }
}

#[factory(Artifact)]
pub struct ArtifactFactory;

impl ArtifactFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Artifact> {
        create!(Artifact {
            public_id: generate_public_id(),
            slug: fake.slug(),
            title: fake.sentence(),
            description: fake.paragraph(),
            visibility: Visibility::Unlisted,
            entry_point: "index.html",
            version: 1,
            user: User::factory(),
        })
    }
}
