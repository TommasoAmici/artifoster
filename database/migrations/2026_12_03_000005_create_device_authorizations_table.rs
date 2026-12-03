use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("device_authorizations", |table| {
            table.id();
            table.string("device_code_hash").unique();
            table.string("user_code_hash").unique();
            table.string("device_name");
            table.string("status").default("pending");
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.timestamp("expires_at");
            table.timestamp("approved_at").nullable();
            table.timestamp("consumed_at").nullable();
            table.timestamps();
        })
        .await
}
