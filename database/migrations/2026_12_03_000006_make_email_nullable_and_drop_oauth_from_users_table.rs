use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.drop_unique(["provider", "provider_id"]);
            table.string("email").nullable().change();
            table.drop_column(["provider", "provider_id"]);
        })
        .await
}
