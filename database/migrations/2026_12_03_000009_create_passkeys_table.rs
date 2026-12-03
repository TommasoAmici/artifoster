use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("passkeys", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.binary("credential_id").unique();
            table.long_text("passkey");
            table.string("label");
            table.timestamp("last_used_at").nullable();
            table.timestamps();

            table.index("user_id");
        })
        .await
}
