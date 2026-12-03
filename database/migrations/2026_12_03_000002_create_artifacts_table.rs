use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("artifacts", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("slug").unique();
            table.string("title");
            table.text("description").nullable();
            table.string("visibility").default("unlisted");
            table.string("entry_point").default("index.html");
            table.integer("version").default(1);
            table.timestamps();

            table.index(["user_id", "updated_at"]);
        })
        .await
}
