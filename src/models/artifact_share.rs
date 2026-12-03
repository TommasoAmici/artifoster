use laravel::model::{BelongsTo, model};
use laravel::prelude::Dates;
use laravel::time::{Timestamp, ToSpan};
use sha2::{Digest, Sha256};

use crate::models::Artifact;

#[model]
pub struct ArtifactShare {
    pub id: u64,
    pub artifact_id: u64,
    #[serde(skip)]
    pub token_hash: String,
    #[serde(skip)]
    pub token_encrypted: String,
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

    pub fn url(&self) -> laravel::Result<String> {
        let token = laravel::crypt::decrypt_string(&self.token_encrypted)?;

        Ok(crate::support::artifacts::share_url(&token))
    }

    /// How long a visitor's access cookie may last, never beyond the share itself.
    pub fn access_expires_at(&self) -> Timestamp {
        let limit = laravel::now().plus(30.days()).timestamp();

        match self.expires_at {
            Some(expires) if expires < limit => expires,
            _ => limit,
        }
    }
}
