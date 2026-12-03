use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{AgentToken, Artifact, Passkey, SshKey};

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: u64,
    pub name: String,
    pub email: Option<String>,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: Option<PasswordHash>,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub webauthn_user_handle: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub artifacts: HasMany<Artifact>,
    #[has_many]
    pub agent_tokens: HasMany<AgentToken>,
    #[has_many]
    pub passkeys: HasMany<Passkey>,
    #[has_many]
    pub ssh_keys: HasMany<SshKey>,
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}

impl User {
    pub fn initials(&self) -> String {
        self.name
            .split_whitespace()
            .filter_map(|part| part.chars().next())
            .take(2)
            .collect::<String>()
            .to_uppercase()
    }
}
