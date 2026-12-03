//! Reads a table from an in-memory SQLite database and prints the seeder that `iseed` would write.
//!
//! ```shell
//! cargo run --example app
//! ```
//!
//! In a real application the provider is registered in `src/app.rs`, and you run `laravel iseed users`.

use laravel::Application;
use laravel::config::database::ConnectionConfig;
use laravel::db;
use laravel_seed_generator::{IseedServiceProvider, ReadOptions, SeederOptions, generate_table};

#[tokio::main]
async fn main() -> laravel::Result<()> {
    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(IseedServiceProvider);
        })
        .with_config(|config, _| {
            let mut memory = ConnectionConfig::new("sqlite::memory:");
            memory.max_connections = 1;
            config.database.default = "primary".into();
            config.database.connections.insert("primary".into(), memory);
        })
        .create();

    app.scope(async || {
        db::query!("CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT NOT NULL, admin BOOLEAN)")
            .statement()
            .await?;
        db::query!("INSERT INTO users (id, name, admin) VALUES (1, 'Ada', 1), (2, 'Grace', 0)")
            .statement()
            .await?;

        let mut read = ReadOptions::default();
        read.order_by = Some("id".into());
        let seeder = generate_table("users", &read, &SeederOptions::default()).await?;

        println!("// database/seeders/{}.rs\n", seeder.name);
        println!("{}", seeder.source);

        Ok(())
    })
    .await
}
