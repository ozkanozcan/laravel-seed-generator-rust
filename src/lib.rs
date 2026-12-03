//! Generate [Laravel Rust](https://laravel.com/rust) seeders from the rows of existing database tables.
//!
//! This is the Rust counterpart of the PHP package [`orangehill/iseed`](https://github.com/orangehill/iseed).
//!
//! The crate has two layers:
//!
//! - The **core** ([`generate_seeder`], [`TableData`], [`SeedValue`], [`register`]) turns rows into the source
//!   of a `#[seeder]` function. It does not depend on a database or on the framework and compiles with
//!   `--no-default-features`.
//! - The **`laravel` feature** (on by default, with a database backend feature such as `sqlite`) adds the
//!   integration in [`integration`]: the `iseed` command, the `iseed` config section, the service provider and the
//!   reader that loads a table through the framework's database layer.
//!
//! ```
//! use laravel_seed_generator::{SeedValue, SeederOptions, TableData, generate_seeder};
//!
//! let data = TableData::new("users", ["id", "name"])
//!     .row([SeedValue::Int(1), SeedValue::Text("Ada".into())]);
//! let seeder = generate_seeder(&data, &SeederOptions::default())?;
//!
//! assert_eq!(seeder.name, "users_table_seeder");
//! assert!(seeder.source.contains("\"name\": \"Ada\""));
//! # Ok::<(), laravel_seed_generator::Error>(())
//! ```

mod error;
mod generator;
mod naming;
pub mod register;
mod render;
mod stub;
mod value;

#[cfg(feature = "laravel")]
pub mod integration;

pub use error::{Error, Result};
pub use generator::{DEFAULT_CHUNK_SIZE, GeneratedSeeder, SeederOptions, TableData, generate_seeder};
pub use naming::seeder_name;
pub use render::{BlobFormat, base64_encode, byte_string_literal, hex_encode, string_literal};
pub use stub::{DEFAULT_STUB, PLACEHOLDERS};
pub use value::{SeedValue, ValueKind};

#[cfg(feature = "laravel")]
pub use integration::{
    Iseed, IseedConfig, IseedServiceProvider, ReadOptions, SortDirection, generate_table, list_tables, read_table,
};
