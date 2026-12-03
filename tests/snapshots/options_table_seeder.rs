use laravel::db::{self, seeder, values};

/// Auto generated seed file for the `options` table.
#[seeder]
pub async fn options_table_seeder() -> laravel::Result<()> {
    laravel::event::dispatch(crate::SeedingStarted).await?;

    let connection = db::default_connection()?;
    connection
        .schema()
        .without_foreign_key_constraints(async |_| {
            db::table("options").delete().await?;

            db::table("options")
                .insert([
                    values! {
                        "id": 1,
                        "payload": __blob_base64("3q0="),
                    },
                    values! {
                        "id": 2,
                        "payload": None::<Vec<u8>>,
                    },
                ])
                .await?;

            Ok(())
        })
        .await?;

    // Reset the PostgreSQL sequence of `id` past the largest seeded id.
    if db::default_connection()?.driver() == db::Driver::Postgres {
        db::query!("SELECT setval(pg_get_serial_sequence('options', 'id'), COALESCE((SELECT MAX(id) FROM options), 1))").select().await?;
    }

    laravel::event::dispatch(crate::SeedingFinished).await?;

    Ok(())
}

/// Decode the base64 text of a binary column.
fn __blob_base64(input: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() / 4 * 3);
    let (mut bits, mut count) = (0_u32, 0_u32);
    for byte in input.bytes() {
        let sextet = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        bits = (bits << 6) | u32::from(sextet);
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    out
}
