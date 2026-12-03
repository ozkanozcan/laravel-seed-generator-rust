//! Generates a seeder from rows you build yourself. No database and no framework are needed.
//!
//! ```shell
//! cargo run --example generate --no-default-features
//! ```

use laravel_seed_generator::{SeedValue, SeederOptions, TableData, ValueKind, generate_seeder};

fn main() -> laravel_seed_generator::Result<()> {
    let users = TableData::new("users", ["id", "name", "email", "verified", "avatar"])
        .row([
            SeedValue::Int(1),
            SeedValue::Text("Ada Lovelace".into()),
            SeedValue::Text("ada@example.com".into()),
            SeedValue::Bool(true),
            SeedValue::Bytes(vec![0x89, 0x50, 0x4e, 0x47]),
        ])
        .row([
            SeedValue::Int(2),
            SeedValue::Text("Özkan \"the\" Özcan".into()),
            SeedValue::Null(ValueKind::Text),
            SeedValue::Bool(false),
            SeedValue::Null(ValueKind::Bytes),
        ]);

    let seeder = generate_seeder(&users, &SeederOptions::default())?;

    println!("// database/seeders/{}.rs\n", seeder.name);
    println!("{}", seeder.source);

    Ok(())
}
