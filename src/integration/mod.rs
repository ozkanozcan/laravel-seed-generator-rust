//! The Laravel Rust integration, behind the `laravel` feature.
//!
//! Everything that touches the framework's API lives in this module so beta changes stay local.
//! The core ([`crate::generate_seeder`], [`crate::TableData`], [`crate::register`]) never depends on it.

mod command;
mod config;
mod provider;
mod reader;

pub use command::Iseed;
pub use config::IseedConfig;
pub use provider::IseedServiceProvider;
pub use reader::{ReadOptions, SortDirection, generate_table, list_tables, read_table};
