use laravel::config::Section;

/// Settings for creating new accounts.
///
/// Sign-ups are closed by default. An instance with no users still allows one
/// sign-up, so the first account can be created normally; after that everyone
/// else links a passkey or SSH key to an existing account. Set this to true to
/// let anyone create an account.
#[derive(Debug, Clone, Section)]
pub struct Signups {
    /// Whether a passkey or a new SSH key can create an account.
    #[env("SIGNUPS_ENABLED", default = false)]
    pub enabled: bool,
}

impl Signups {
    pub fn is_enabled() -> bool {
        laravel::config().section::<Self>().enabled
    }
}
