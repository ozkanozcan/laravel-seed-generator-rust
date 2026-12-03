use std::fmt::Write as _;

use crate::error::{Error, Result};
use crate::naming::seeder_name;
use crate::render::{BlobFormat, Helpers, string_literal, value_expression};
use crate::stub::{DEFAULT_STUB, Parts, fill};
use crate::value::SeedValue;

/// Rows are written this many per `insert` unless [`SeederOptions::chunk_size`] says otherwise.
pub const DEFAULT_CHUNK_SIZE: usize = 500;

/// Stay below the smallest bound-parameter limit of the supported databases (32,766 on SQLite) in one `insert`.
const MAX_PARAMETERS_PER_INSERT: usize = 30_000;

/// The rows of one table, ready to be written as a seeder.
#[derive(Debug, Clone, PartialEq)]
pub struct TableData {
    /// The table name.
    pub table: String,
    /// The column names, in the order of each row's values.
    pub columns: Vec<String>,
    /// The rows. Each has one value per column.
    pub rows: Vec<Vec<SeedValue>>,
}

impl TableData {
    /// A table without rows.
    #[must_use]
    pub fn new(table: impl Into<String>, columns: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            table: table.into(),
            columns: columns.into_iter().map(Into::into).collect(),
            rows: Vec::new(),
        }
    }

    /// Add a row.
    #[must_use]
    pub fn row(mut self, values: impl IntoIterator<Item = SeedValue>) -> Self {
        self.rows.push(values.into_iter().collect());
        self
    }
}

/// How a seeder is written. The fields mirror the options of `php artisan iseed`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SeederOptions {
    /// `--classnameprefix`: text put before the table in the seeder's name.
    pub prefix: Option<String>,
    /// `--classnamesuffix`: text put after `table` in the seeder's name.
    pub suffix: Option<String>,
    /// `--database`: write the statements against this connection instead of the default one.
    pub connection: Option<String>,
    /// `--chunksize`: the most rows in one `insert`. Wide tables get smaller chunks, so a single statement never
    /// binds more than 30,000 values.
    pub chunk_size: usize,
    /// `--prerun`: the path of a unit-struct event, such as `crate::events::SeedingStarted`, dispatched before
    /// the table is touched. A listener that fails stops the seeder.
    pub prerun: Option<String>,
    /// `--postrun`: the path of a unit-struct event dispatched after the rows are inserted.
    pub postrun: Option<String>,
    /// `--skip-fk-checks`: run the statements with foreign key checks off.
    pub skip_fk_checks: bool,
    /// `--reset-sequences`: after seeding, move the PostgreSQL sequence of the `id` column past the largest id.
    pub reset_sequences: bool,
    /// How binary columns are written.
    pub blob_format: BlobFormat,
    /// A custom seeder template (`stub_path`). `None` uses [`DEFAULT_STUB`].
    pub stub: Option<String>,
}

impl Default for SeederOptions {
    fn default() -> Self {
        Self {
            prefix: None,
            suffix: None,
            connection: None,
            chunk_size: DEFAULT_CHUNK_SIZE,
            prerun: None,
            postrun: None,
            skip_fk_checks: false,
            reset_sequences: false,
            blob_format: BlobFormat::default(),
            stub: None,
        }
    }
}

/// A generated seeder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedSeeder {
    /// The function, module and file stem, such as `users_table_seeder`.
    pub name: String,
    /// The source of the file `<name>.rs`.
    pub source: String,
}

fn check_event_path(path: &str) -> Result<()> {
    let valid = !path.is_empty()
        && path.split("::").all(|segment| {
            let mut characters = segment.chars();
            characters
                .next()
                .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
                && characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
        });
    if valid {
        Ok(())
    } else {
        Err(Error::InvalidName {
            name: path.to_owned(),
            reason: "an event is a Rust path such as `crate::events::SeedingStarted`",
        })
    }
}

fn check_sql_name(name: &str, what: &'static str) -> Result<()> {
    if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        Ok(())
    } else {
        Err(Error::InvalidName {
            name: name.to_owned(),
            reason: what,
        })
    }
}

fn indent(out: &mut String, levels: usize) {
    for _ in 0..levels {
        out.push_str("    ");
    }
}

fn table_expression(table: &str, connection: Option<&str>) -> String {
    let mut out = format!("db::table({})", string_literal(table));
    if let Some(connection) = connection {
        let _ = write!(out, ".connection({})", string_literal(connection));
    }
    out
}

/// The `delete` and `insert` statements, indented by `level` levels.
fn data_statements(data: &TableData, options: &SeederOptions, level: usize, helpers: &mut Helpers) -> (String, String) {
    let table = table_expression(&data.table, options.connection.as_deref());
    let mut delete = String::new();
    indent(&mut delete, level);
    let _ = writeln!(delete, "{table}.delete().await?;");

    let mut inserts = String::new();
    let columns = data.columns.len().max(1);
    let chunk_size = options
        .chunk_size
        .max(1)
        .min((MAX_PARAMETERS_PER_INSERT / columns).max(1));
    for chunk in data.rows.chunks(chunk_size) {
        inserts.push('\n');
        indent(&mut inserts, level);
        let _ = writeln!(inserts, "{table}");
        indent(&mut inserts, level + 1);
        inserts.push_str(".insert([\n");
        for row in chunk {
            indent(&mut inserts, level + 2);
            inserts.push_str("values! {\n");
            for (column, value) in data.columns.iter().zip(row) {
                indent(&mut inserts, level + 3);
                let _ = writeln!(
                    inserts,
                    "{}: {},",
                    string_literal(column),
                    value_expression(value, options.blob_format, helpers)
                );
            }
            indent(&mut inserts, level + 2);
            inserts.push_str("},\n");
        }
        indent(&mut inserts, level + 1);
        inserts.push_str("])\n");
        indent(&mut inserts, level + 1);
        inserts.push_str(".await?;\n");
    }

    (delete, inserts)
}

fn event_statement(event: Option<&str>) -> Result<String> {
    let Some(event) = event else {
        return Ok(String::new());
    };
    check_event_path(event)?;

    Ok(format!("    laravel::event::dispatch({event}).await?;\n\n"))
}

fn reset_sequence(data: &TableData, connection: Option<&str>) -> Result<String> {
    if !data.columns.iter().any(|column| column == "id") {
        return Ok(String::new());
    }
    check_sql_name(
        &data.table,
        "`reset_sequences` needs a table name of letters, digits and underscores",
    )?;
    let sql = format!(
        "SELECT setval(pg_get_serial_sequence('{table}', 'id'), COALESCE((SELECT MAX(id) FROM {table}), 1))",
        table = data.table
    );
    let literal = string_literal(&sql);
    let mut out = String::from("\n    // Reset the PostgreSQL sequence of `id` past the largest seeded id.\n");
    match connection {
        Some(connection) => {
            let _ = write!(
                out,
                "    let connection = db::connection({})?;\n    if connection.driver() == db::Driver::Postgres {{\n        connection.query({literal}).select().await?;\n    }}\n",
                string_literal(connection)
            );
        }
        None => {
            let _ = write!(
                out,
                "    if db::default_connection()?.driver() == db::Driver::Postgres {{\n        db::query!({literal}).select().await?;\n    }}\n"
            );
        }
    }

    Ok(out)
}

/// Write the seeder for `data`.
///
/// The generated file defines one `#[seeder]` function, named by [`seeder_name`](crate::seeder_name), that deletes
/// the table's rows and inserts the given ones in chunks, like iSeed's `DB::table(..)->delete()` and `insert()`.
///
/// # Errors
///
/// Returns an error when the table name cannot make a seeder name, a row has the wrong number of values, an event
/// path is not a Rust path, or a custom stub uses an unknown placeholder.
pub fn generate_seeder(data: &TableData, options: &SeederOptions) -> Result<GeneratedSeeder> {
    let name = seeder_name(&data.table, options.prefix.as_deref(), options.suffix.as_deref())?;
    for (row, values) in data.rows.iter().enumerate() {
        if values.len() != data.columns.len() {
            return Err(Error::RowWidth {
                table: data.table.clone(),
                row,
                found: values.len(),
                expected: data.columns.len(),
            });
        }
    }

    let prerun = event_statement(options.prerun.as_deref())?;
    let postrun = event_statement(options.postrun.as_deref())?;
    let mut helpers = Helpers::default();

    let level = if options.skip_fk_checks { 3 } else { 1 };
    let (delete, inserts) = data_statements(data, options, level, &mut helpers);
    let mut statements = String::new();
    if options.skip_fk_checks {
        statements.push_str("    let connection = ");
        match options.connection.as_deref() {
            Some(connection) => {
                let _ = writeln!(statements, "db::connection({})?;", string_literal(connection));
            }
            None => statements.push_str("db::default_connection()?;\n"),
        }
        statements
            .push_str("    connection\n        .schema()\n        .without_foreign_key_constraints(async |_| {\n");
        statements.push_str(&delete);
        statements.push_str(&inserts);
        statements.push_str("\n            Ok(())\n        })\n        .await?;\n");
    } else {
        statements.push_str(&delete);
        statements.push_str(&inserts);
    }
    if options.reset_sequences {
        statements.push_str(&reset_sequence(data, options.connection.as_deref())?);
    }
    statements.push('\n');

    let connection_call = options
        .connection
        .as_deref()
        .map(|connection| format!(".connection({})", string_literal(connection)))
        .unwrap_or_default();
    let imports = if data.rows.is_empty() {
        "use laravel::db::{self, seeder};"
    } else {
        "use laravel::db::{self, seeder, values};"
    };
    let parts = Parts {
        imports,
        function: &name,
        table: &data.table,
        connection: &connection_call,
        statements: &statements,
        inserts: &inserts,
        prerun: &prerun,
        postrun: &postrun,
        helpers: &helpers.source(),
    };
    let source = fill(options.stub.as_deref().unwrap_or(DEFAULT_STUB), &parts)?;

    Ok(GeneratedSeeder { name, source })
}
