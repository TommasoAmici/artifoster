use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("artifact_files", |table| {
            table.id();
            table.foreign_id("artifact_id").constrained().cascade_on_delete();
            table.string("path");
            table.binary("content");
            table.string("content_type");
            table.integer("size");
            table.timestamps();

            table.unique(["artifact_id", "path"]);
        })
        .await
}
