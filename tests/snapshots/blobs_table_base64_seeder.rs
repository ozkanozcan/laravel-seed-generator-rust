use laravel::db::{self, seeder, values};

/// Auto generated seed file for the `blobs` table.
#[seeder]
pub async fn blobs_table_base64_seeder() -> laravel::Result<()> {
    db::table("blobs").delete().await?;

    db::table("blobs")
        .insert([
            values! {
                "id": 1,
                "data": __blob_base64("AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8gISIjJCUmJygpKissLS4vMDEyMzQ1Njc4OTo7PD0+P0BBQkNERUZHSElKS0xNTk9QUVJTVFVWV1hZWltcXV5fYGFiY2RlZmdoaWprbG1ub3BxcnN0dXZ3eHl6e3x9fn+AgYKDhIWGh4iJiouMjY6PkJGSk5SVlpeYmZqbnJ2en6ChoqOkpaanqKmqq6ytrq+wsbKztLW2t7i5uru8vb6/wMHCw8TFxsfIycrLzM3Oz9DR0tPU1dbX2Nna29zd3t/g4eLj5OXm5+jp6uvs7e7v8PHy8/T19vf4+fr7/P3+/w=="),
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
                "data": __blob_base64("AA=="),
            },
            values! {
                "id": 5,
                "data": __blob_base64("InF1b3RlXCDigg=="),
            },
            values! {
                "id": 6,
                "data": __blob_base64("+/8="),
            },
        ])
        .await?;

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
