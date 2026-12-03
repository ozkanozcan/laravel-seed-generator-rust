use laravel::db::{self, seeder, values};

/// Auto generated seed file for the `orders` table.
#[seeder]
pub async fn reporting_orders_table_seeder() -> laravel::Result<()> {
    let connection = db::connection("reporting")?;
    connection
        .schema()
        .without_foreign_key_constraints(async |_| {
            db::table("orders").connection("reporting").delete().await?;

            db::table("orders").connection("reporting")
                .insert([
                    values! {
                        "id": 1,
                        "payload": b"a\"\\\x00\xff",
                    },
                ])
                .await?;

            Ok(())
        })
        .await?;

    // Reset the PostgreSQL sequence of `id` past the largest seeded id.
    let connection = db::connection("reporting")?;
    if connection.driver() == db::Driver::Postgres {
        connection.query("SELECT setval(pg_get_serial_sequence('orders', 'id'), COALESCE((SELECT MAX(id) FROM orders), 1))").select().await?;
    }

    Ok(())
}
