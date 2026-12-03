use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::Dates;
use laravel::time::{Timestamp, ToSpan};
use sha2::{Digest, Sha256};

use crate::models::User;

#[model]
pub struct AgentToken {
    pub id: u64,
    pub user_id: u64,
    pub name: String,
    #[serde(skip)]
    pub token_hash: String,
    pub last_used_at: Option<Timestamp>,
    pub expires_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl AgentToken {
    pub fn generate() -> String {
        format!("af_{}", laravel::str::random(48))
    }

    pub fn hash(token: &str) -> String {
        hex::encode(Sha256::digest(token.as_bytes()))
    }

    pub async fn find_by_plaintext(token: &str) -> laravel::Result<Option<Self>> {
        Self::first_where(Self::token_hash.eq(Self::hash(token))).await
    }

    pub fn is_expired(&self) -> bool {
        laravel::now().timestamp() >= self.expires_at
    }
}

#[factory(AgentToken)]
pub struct AgentTokenFactory;

impl AgentTokenFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<AgentToken> {
        create!(AgentToken {
            name: "Test agent",
            token_hash: AgentToken::hash(&laravel::str::random(32)),
            expires_at: laravel::now().plus(90.days()).timestamp(),
            user: User::factory(),
        })
    }
}
