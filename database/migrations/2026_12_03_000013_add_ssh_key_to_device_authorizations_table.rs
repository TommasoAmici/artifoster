use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("device_authorizations", |table| {
            table.text("public_key").nullable();
            table.string("fingerprint").nullable();
            table.string("key_label").nullable();
        })
        .await
}
