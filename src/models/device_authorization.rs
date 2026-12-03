use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{AgentToken, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DeviceStatus {
    Pending,
    Approved,
    Denied,
    Consumed,
}

#[model]
pub struct DeviceAuthorization {
    pub id: u64,
    pub device_code_hash: String,
    pub user_code_hash: String,
    pub device_name: String,
    pub status: DeviceStatus,
    pub user_id: Option<u64>,
    pub public_key: Option<String>,
    pub fingerprint: Option<String>,
    pub key_label: Option<String>,
    pub expires_at: Timestamp,
    pub approved_at: Option<Timestamp>,
    pub consumed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

impl DeviceAuthorization {
    pub fn hash_code(code: &str) -> String {
        AgentToken::hash(code)
    }

    pub async fn find_by_device_code(device_code: &str) -> laravel::Result<Option<Self>> {
        Self::first_where(Self::device_code_hash.eq(Self::hash_code(device_code))).await
    }

    pub async fn find_by_user_code(user_code: &str) -> laravel::Result<Option<Self>> {
        let normalized = Self::normalize_code(user_code);

        if normalized.len() != 8 {
            return Ok(None);
        }

        Self::first_where(Self::user_code_hash.eq(Self::hash_code(&normalized))).await
    }

    pub fn is_expired(&self) -> bool {
        laravel::now().timestamp() >= self.expires_at
    }

    pub fn normalize_code(input: &str) -> String {
        input
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_uppercase()
    }

    pub fn format_code(code: &str) -> String {
        let normalized = Self::normalize_code(code);

        if normalized.len() == 8 {
            format!("{}-{}", &normalized[..4], &normalized[4..])
        } else {
            normalized
        }
    }
}
