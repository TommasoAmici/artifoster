use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::models::User;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SshChallengeKind {
    Login,
    Link,
    Enroll,
}

#[model]
pub struct SshChallenge {
    pub id: u64,
    pub kind: SshChallengeKind,
    #[serde(skip)]
    pub challenge_hash: String,
    pub public_key: String,
    pub fingerprint: String,
    pub key_label: String,
    pub device_name: String,
    pub user_id: Option<u64>,
    pub expires_at: Timestamp,
    pub consumed_at: Option<Timestamp>,
    #[default]
    pub attempts: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

impl SshChallenge {
    pub fn hash(challenge: &str) -> String {
        hex::encode(Sha256::digest(challenge.as_bytes()))
    }

    pub async fn find_by_challenge(challenge: &str) -> laravel::Result<Option<Self>> {
        Self::first_where(Self::challenge_hash.eq(Self::hash(challenge))).await
    }

    pub fn is_expired(&self) -> bool {
        laravel::now().timestamp() >= self.expires_at
    }

    pub fn is_consumed(&self) -> bool {
        self.consumed_at.is_some()
    }

    pub fn is_locked(&self) -> bool {
        self.attempts >= 5
    }

    pub fn namespace(&self) -> &'static str {
        match self.kind {
            SshChallengeKind::Login | SshChallengeKind::Enroll => crate::support::ssh::LOGIN_NAMESPACE,
            SshChallengeKind::Link => crate::support::ssh::LINK_NAMESPACE,
        }
    }
}
