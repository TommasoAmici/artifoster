use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::models::User;

#[model]
pub struct SshLinkCode {
    pub id: u64,
    pub user_id: u64,
    #[serde(skip)]
    pub code_hash: String,
    pub expires_at: Timestamp,
    pub consumed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl SshLinkCode {
    pub fn generate() -> String {
        laravel::str::random(8).to_uppercase()
    }

    pub fn normalize(code: &str) -> String {
        code.chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_uppercase()
    }

    pub fn format(code: &str) -> String {
        let normalized = Self::normalize(code);

        if normalized.len() == 8 {
            format!("{}-{}", &normalized[..4], &normalized[4..])
        } else {
            normalized
        }
    }

    pub fn hash(code: &str) -> String {
        hex::encode(Sha256::digest(Self::normalize(code).as_bytes()))
    }

    pub async fn find_by_code(code: &str) -> laravel::Result<Option<Self>> {
        Self::first_where(Self::code_hash.eq(Self::hash(code))).await
    }

    pub fn is_expired(&self) -> bool {
        laravel::now().timestamp() >= self.expires_at
    }

    pub fn is_consumed(&self) -> bool {
        self.consumed_at.is_some()
    }
}
