use laravel::model::{BelongsTo, model};
use laravel::prelude::StatusCode;
use laravel::time::Timestamp;
use webauthn_rs::prelude::Passkey as WebauthnPasskey;

use crate::models::User;

#[model]
pub struct Passkey {
    pub id: u64,
    pub user_id: u64,
    pub credential_id: Vec<u8>,
    #[serde(skip)]
    pub passkey: String,
    pub label: String,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl Passkey {
    pub fn webauthn(&self) -> Option<WebauthnPasskey> {
        serde_json::from_str(&self.passkey).ok()
    }

    pub fn store_webauthn(&mut self, passkey: &WebauthnPasskey) -> laravel::Result<()> {
        self.passkey = serde_json::to_string(passkey)
            .map_err(|error| laravel::Error::new(StatusCode::INTERNAL_SERVER_ERROR, error))?;
        self.credential_id = passkey.cred_id().to_vec();

        Ok(())
    }

    pub async fn find_by_credential_id(credential_id: &[u8]) -> laravel::Result<Option<Self>> {
        Self::first_where(Self::credential_id.eq(credential_id.to_vec())).await
    }
}
