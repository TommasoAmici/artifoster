use laravel::config::Section;

/// Settings for creating new accounts.
///
/// Sign-ups are open by default. Close them on a private instance, where an
/// administrator provisions the first account and everyone else links a
/// passkey or SSH key to it.
#[derive(Debug, Clone, Section)]
pub struct Signups {
    /// Whether a passkey or a new SSH key can create an account.
    #[env("SIGNUPS_ENABLED", default = true)]
    pub enabled: bool,
}

impl Signups {
    pub fn is_enabled() -> bool {
        laravel::config().section::<Self>().enabled
    }
}
