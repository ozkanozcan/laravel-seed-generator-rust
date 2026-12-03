use laravel::db::{self, seeder, values};

/// Auto generated seed file for the `blobs` table.
#[seeder]
pub async fn blobs_table_hex_seeder() -> laravel::Result<()> {
    db::table("blobs").delete().await?;

    db::table("blobs")
        .insert([
            values! {
                "id": 1,
                "data": __blob_hex("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f202122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e3f404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f606162636465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e7f808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9e9fa0a1a2a3a4a5a6a7a8a9aaabacadaeafb0b1b2b3b4b5b6b7b8b9babbbcbdbebfc0c1c2c3c4c5c6c7c8c9cacbcccdcecfd0d1d2d3d4d5d6d7d8d9dadbdcdddedfe0e1e2e3e4e5e6e7e8e9eaebecedeeeff0f1f2f3f4f5f6f7f8f9fafbfcfdfeff"),
            },
            values! {
                "id": 2,
                "data": Vec::<u8>::new(),
            },
            values! {
                "id": 3,
                "data": None::<Vec<u8>>,
            },
            values! {
                "id": 4,
                "data": __blob_hex("00"),
            },
            values! {
                "id": 5,
                "data": __blob_hex("2271756f74655c20e282"),
            },
            values! {
                "id": 6,
                "data": __blob_hex("fbff"),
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
