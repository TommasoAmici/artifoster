use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("ssh_link_codes", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("code_hash").unique();
            table.timestamp("expires_at");
            table.timestamp("consumed_at").nullable();
            table.timestamps();
        })
        .await
}
