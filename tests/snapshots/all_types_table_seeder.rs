use laravel::db::{self, seeder, values};

/// Auto generated seed file for the `all_types` table.
#[seeder]
pub async fn all_types_table_seeder() -> laravel::Result<()> {
    db::table("all_types").delete().await?;

    db::table("all_types")
        .insert([
            values! {
                "id": 1,
                "flag": true,
                "big": 18446744073709551615_u64,
                "ratio": 0.1,
                "price": "19.99".parse::<laravel::numeric::Decimal>()?,
                "name": "He said \"hi\"\\ path\nnew line\ttab 'single' {{table}} #[seeder]",
                "blob": __blob_hex("000102feff"),
                "day": "2024-02-29".parse::<laravel::time::civil::Date>()?,
                "at": "15:30:00".parse::<laravel::time::civil::Time>()?,
                "local": "2024-02-29T15:30:00".parse::<laravel::time::civil::DateTime>()?,
                "stamp": "2024-02-29T15:30:00Z".parse::<laravel::time::Timestamp>()?,
                "doc": laravel::db::Value::json(serde_json::from_str::<serde_json::Value>("{\"a\":[1,2,{\"b\":null}]}")?),
                "uuid": "67e55044-10b1-426f-9247-bb680e5fe0c8".parse::<laravel::str::Uuid>()?,
            },
            values! {
                "id": -9223372036854775807_i64,
                "flag": false,
                "big": None::<u64>,
                "ratio": f64::INFINITY,
                "price": None::<laravel::numeric::Decimal>,
                "name": "Özkan Özcan çğış 日本語 😀",
                "blob": Vec::<u8>::new(),
                "day": None::<laravel::time::civil::Date>,
                "at": None::<laravel::time::civil::Time>,
                "local": None::<laravel::time::civil::DateTime>,
                "stamp": None::<laravel::time::Timestamp>,
                "doc": laravel::db::Value::Json(None),
                "uuid": None::<laravel::str::Uuid>,
            },
        ])
        .await?;

    Ok(())
}

/// Decode the hexadecimal text of a binary column.
fn __blob_hex(input: &str) -> Vec<u8> {
    input
        .as_bytes()
        .chunks(2)
        .filter_map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}
