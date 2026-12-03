use laravel::db::{self, seeder, values};

/// Auto generated seed file for the `items` table.
#[seeder]
pub async fn items_table_seeder() -> laravel::Result<()> {
    db::table("items").delete().await?;

    db::table("items")
        .insert([
            values! {
                "id": 1,
                "name": "plain",
                "note": None::<String>,
                "active": true,
                "qty": 42,
                "price": 3.5,
                "balance": 19.99,
                "payload": __blob_hex("000102fdfeff"),
                "created_at": "2024-02-29 15:30:00",
                "birthday": "2024-02-29",
                "code": "007",
            },
            values! {
                "id": 2,
                "name": "He said \"hi\"\\ path\nnew line\ttab 'single' {{table}} #[seeder] \0 \u{7} \r\n end",
                "note": "a note",
                "active": false,
                "qty": -1,
                "price": 0.1,
                "balance": 0.1,
                "payload": Vec::<u8>::new(),
                "created_at": "2024-02-29T15:30:00.123456Z",
                "birthday": None::<laravel::time::civil::Date>,
                "code": "",
            },
            values! {
                "id": 3,
                "name": "Özkan Özcan çğışÖÜ 日本語 😀 é \u{200d} \u{2028}",
                "note": "",
                "active": None::<bool>,
                "qty": 9223372036854775807_i64,
                "price": 1e300,
                "balance": None::<laravel::numeric::Decimal>,
                "payload": None::<Vec<u8>>,
                "created_at": None::<laravel::time::civil::DateTime>,
                "birthday": None::<laravel::time::civil::Date>,
                "code": None::<String>,
            },
            values! {
                "id": 4,
                "name": "big",
                "note": None::<String>,
                "active": true,
                "qty": -9223372036854775808_i64,
                "price": -2.5e-7,
                "balance": None::<laravel::numeric::Decimal>,
                "payload": None::<Vec<u8>>,
                "created_at": None::<laravel::time::civil::DateTime>,
                "birthday": None::<laravel::time::civil::Date>,
                "code": "5",
            },
            values! {
                "id": 5,
                "name": "whole",
                "note": None::<String>,
                "active": false,
                "qty": None::<i64>,
                "price": 3.0,
                "balance": None::<laravel::numeric::Decimal>,
                "payload": None::<Vec<u8>>,
                "created_at": None::<laravel::time::civil::DateTime>,
                "birthday": None::<laravel::time::civil::Date>,
                "code": None::<String>,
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
