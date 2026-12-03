use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("ssh_keys", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("fingerprint").unique();
            table.text("public_key");
            table.string("label");
            table.timestamp("last_used_at").nullable();
            table.timestamp("revoked_at").nullable();
            table.timestamps();

            table.index("user_id");
        })
        .await
}
