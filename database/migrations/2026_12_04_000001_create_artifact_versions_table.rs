use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("artifact_versions", |table| {
            table.id();
            table.foreign_id("artifact_id").constrained().cascade_on_delete();
            table.integer("version");
            table.string("entry_point").default("index.html");
            table.timestamps();

            table.unique(["artifact_id", "version"]);
        })
        .await?;

    // Existing artifacts already carry their current version and entry point.
    tx.query(
        "INSERT INTO artifact_versions (artifact_id, version, entry_point, created_at, updated_at)
         SELECT id, version, entry_point, created_at, updated_at FROM artifacts",
    )
    .statement()
    .await?;

    Ok(())
}
