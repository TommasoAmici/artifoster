use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::models::Artifact;

#[model]
pub struct ArtifactShare {
    pub id: u64,
    pub artifact_id: u64,
    #[serde(skip)]
    pub token_hash: String,
    pub expires_at: Option<Timestamp>,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub artifact: BelongsTo<Artifact>,
}

impl ArtifactShare {
    pub fn generate() -> String {
        laravel::str::random(48)
    }

    pub fn hash(token: &str) -> String {
        hex::encode(Sha256::digest(token.as_bytes()))
    }

    pub async fn find_by_token(token: &str) -> laravel::Result<Option<Self>> {
        Self::first_where(Self::token_hash.eq(Self::hash(token))).await
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at
            .is_some_and(|expires| laravel::now().timestamp() >= expires)
    }

    pub fn is_active(&self) -> bool {
        !self.is_expired()
    }
}
