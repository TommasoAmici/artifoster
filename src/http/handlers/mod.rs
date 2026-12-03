use crate::config::Signups;
use crate::models::User;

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

/// Whether someone can create an account from the public sign-up screens.
///
/// An instance with no users always allows one sign-up, even when
/// `SIGNUPS_ENABLED` is false, so the operator can create the first account
/// without turning sign-ups on and restarting.
pub(crate) async fn signups_open() -> laravel::Result<bool> {
    if Signups::is_enabled() {
        return Ok(true);
    }

    Ok(!User::query().exists().await?)
}

/// Reject the request when public sign-ups are closed.
pub(crate) async fn ensure_signups_open() -> laravel::Result<()> {
    if !signups_open().await? {
        laravel::abort!(403, "Sign-ups are closed.");
    }

    Ok(())
}
