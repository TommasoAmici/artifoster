use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("artifact_shares", |table| {
            table.id();
            table.foreign_id("artifact_id").constrained().cascade_on_delete();
            table.string("token_hash").unique();
            table.text("token_encrypted");
            table.timestamp("expires_at").nullable();
            table.timestamp("last_used_at").nullable();
            table.timestamps();

            table.index("artifact_id");
        })
        .await
}
