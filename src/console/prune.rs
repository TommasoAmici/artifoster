use laravel::console::{Console, command};
use laravel::db::{self, col};

/// Delete authentication records that can no longer be used.
#[command("security:prune")]
pub async fn prune(console: &mut Console) -> laravel::Result<()> {
    let now = laravel::now().timestamp();

    let ssh_challenges = db::table("ssh_challenges")
        .filter(col("expires_at").le(&now))
        .delete()
        .await?;
    let ssh_link_codes = db::table("ssh_link_codes")
        .filter(col("expires_at").le(&now))
        .delete()
        .await?;
    let login_links = db::table("login_links")
        .filter(col("expires_at").le(&now))
        .delete()
        .await?;
    let device_authorizations = db::table("device_authorizations")
        .filter(col("expires_at").le(&now))
        .delete()
        .await?;
    let artifact_shares = db::table("artifact_shares")
        .filter(col("expires_at").is_not_null())
        .filter(col("expires_at").le(&now))
        .delete()
        .await?;

    let total =
        ssh_challenges + ssh_link_codes + login_links + device_authorizations + artifact_shares;

    console.success(format!("Pruned {total} expired authentication record(s)."));

    Ok(())
}
