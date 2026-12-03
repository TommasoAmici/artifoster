use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("login_links", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("token_hash").unique();
            table.timestamp("expires_at");
            table.timestamp("consumed_at").nullable();
            table.timestamps();

            table.index("user_id");
        })
        .await
}
