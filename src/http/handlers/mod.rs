use crate::config::Signups;

pub mod account;
pub mod activations;
pub mod agent_auth;
pub mod agent_tokens;
pub mod artifact_serving;
pub mod artifact_shares;
pub mod artifacts;
pub mod auth;
pub mod dashboard;
pub mod login_links;
pub mod manage_artifacts;
pub mod passkeys;
pub mod skill;
pub mod ssh_auth;
pub mod ssh_keys;
pub mod welcome;

/// Reject the request when public sign-ups are closed.
pub(crate) fn ensure_signups_open() -> laravel::Result<()> {
    if !Signups::is_enabled() {
        laravel::abort!(403, "Sign-ups are closed.");
    }

    Ok(())
}
