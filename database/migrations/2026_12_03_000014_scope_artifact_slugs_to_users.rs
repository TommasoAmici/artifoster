use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("artifacts", |table| {
            table.drop_unique(["slug"]);
            table.unique(["user_id", "slug"]);
        })
        .await
}
