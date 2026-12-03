use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("ssh_challenges", |table| {
            table.id();
            table.string("kind").default("login");
            table.string("challenge_hash").unique();
            table.text("public_key");
            table.string("fingerprint");
            table.string("key_label");
            table.string("device_name");
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.timestamp("expires_at");
            table.timestamp("consumed_at").nullable();
            table.integer("attempts").default(0);
            table.timestamps();
        })
        .await
}
