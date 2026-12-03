use laravel::db::{self, seeder, values};

/// Auto generated seed file for the `parents` table.
#[seeder]
pub async fn parents_table_fk_seeder() -> laravel::Result<()> {
    let connection = db::default_connection()?;
    connection
        .schema()
        .without_foreign_key_constraints(async |_| {
            db::table("parents").delete().await?;

            db::table("parents")
                .insert([
                    values! {
                        "id": 1,
                        "name": "a",
                    },
                    values! {
                        "id": 2,
                        "name": "b",
                    },
                ])
                .await?;

            Ok(())
        })
        .await?;

    Ok(())
}
