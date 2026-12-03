use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::models::User;

#[model]
pub struct LoginLink {
    pub id: u64,
    pub user_id: u64,
    #[serde(skip)]
    pub token_hash: String,
    pub expires_at: Timestamp,
    pub consumed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl LoginLink {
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
        laravel::now().timestamp() >= self.expires_at
    }

    pub fn is_consumed(&self) -> bool {
        self.consumed_at.is_some()
    }
}
