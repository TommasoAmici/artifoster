use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("artifact_files", |table| {
            table.foreign_id("artifact_version_id").nullable();
        })
        .await?;

    tx.query(
        "UPDATE artifact_files
         SET artifact_version_id = (
             SELECT artifact_versions.id
             FROM artifact_versions
             JOIN artifacts ON artifacts.id = artifact_versions.artifact_id
             WHERE artifact_versions.artifact_id = artifact_files.artifact_id
               AND artifact_versions.version = artifacts.version
         )",
    )
    .statement()
    .await?;

    tx.schema()
        .alter("artifact_files", |table| {
            table.drop_unique(["artifact_id", "path"]);
            table.foreign(["artifact_version_id"])
                .references("artifact_versions", ["id"])
                .cascade_on_delete();
            table.unique(["artifact_version_id", "path"]);
            table.index(["artifact_id"]);
        })
        .await?;

    Ok(())
}
