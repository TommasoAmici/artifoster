use laravel::db;
use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("artifacts", |table| {
            table.string("public_id").nullable();
        })
        .await?;

    let ids = db::query!("SELECT id FROM artifacts").select_as::<i64>().await?;

    for id in ids {
        let public_id = laravel::str::random(22);

        db::query!("UPDATE artifacts SET public_id = {public_id} WHERE id = {id}")
            .update()
            .await?;
    }

    tx.schema()
        .alter("artifacts", |table| {
            table.string("public_id").change();
            table.unique("public_id");
        })
        .await
}
