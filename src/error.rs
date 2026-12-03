use std::path::PathBuf;

/// Everything that can go wrong while generating a seeder.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A table, column or class-name part cannot be turned into a Rust identifier or SQL name.
    #[error("`{name}` cannot be used here: {reason}")]
    InvalidName {
        /// The rejected text.
        name: String,
        /// Why it was rejected.
        reason: &'static str,
    },
    /// A row does not have one value per column.
    #[error("row {row} of table `{table}` has {found} values but the table has {expected} columns")]
    RowWidth {
        /// The table name.
        table: String,
        /// Zero-based row index.
        row: usize,
        /// Number of values found.
        found: usize,
        /// Number of columns.
        expected: usize,
    },
    /// The custom stub has an unknown placeholder.
    #[error("the seeder stub uses the unknown placeholder `{{{{{0}}}}}`")]
    UnknownPlaceholder(String),
    /// `database/seeders/mod.rs` has no default seeder to register the call in.
    #[error("no `#[seeder(default)]` function was found in the seeders module, so the call was not registered")]
    NoDefaultSeeder,
    /// A file could not be read or written.
    #[error("{action} `{}`: {source}", path.display())]
    Io {
        /// What was being done, such as `could not write`.
        action: &'static str,
        /// The file.
        path: PathBuf,
        /// The cause.
        #[source]
        source: std::io::Error,
    },
    /// The table does not exist on the connection.
    #[error("table `{0}` was not found")]
    TableNotFound(String),
    /// The database could not be read.
    #[error("database error: {0}")]
    Database(String),
}

/// A `Result` with this crate's [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

#[cfg(feature = "laravel")]
impl From<laravel::Error> for Error {
    fn from(error: laravel::Error) -> Self {
        Self::Database(error.to_string())
    }
}
