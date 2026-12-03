use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::User;

#[model]
pub struct SshKey {
    pub id: u64,
    pub user_id: u64,
    pub fingerprint: String,
    pub public_key: String,
    pub label: String,
    pub last_used_at: Option<Timestamp>,
    pub revoked_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl SshKey {
    pub fn is_active(&self) -> bool {
        self.revoked_at.is_none()
    }

    pub async fn find_active(fingerprint: &str) -> laravel::Result<Option<Self>> {
        Self::first_where(Self::fingerprint.eq(fingerprint) & Self::revoked_at.is_null()).await
    }
}
