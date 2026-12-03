//! Reads a table through the framework's database layer and turns it into a [`TableData`].

use std::fmt;
use std::str::FromStr;

use ::laravel::db::{self, AnyConnection, AnyRow, FromRow, col};

use crate::error::{Error, Result};
use crate::generator::{GeneratedSeeder, SeederOptions, TableData, generate_seeder};
use crate::value::{SeedValue, ValueKind};

#[cfg(any(feature = "sqlite", feature = "postgres", feature = "mysql"))]
use ::laravel::db::sqlx::{Row as _, TypeInfo as _, ValueRef as _};

/// `--direction`: which way `--orderby` sorts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortDirection {
    /// Smallest first.
    #[default]
    Asc,
    /// Largest first.
    Desc,
}

impl FromStr for SortDirection {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "" | "asc" => Ok(Self::Asc),
            "desc" => Ok(Self::Desc),
            _ => Err(Error::InvalidName {
                name: value.to_owned(),
                reason: "a direction is `asc` or `desc`",
            }),
        }
    }
}

/// Which rows and columns of a table to read, like iSeed's `--max`, `--skip`, `--exclude`, `--orderby`,
/// `--direction` and `--where`.
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct ReadOptions {
    /// `--database`: the connection to read from; the default connection when `None`.
    pub connection: Option<String>,
    /// `--max`: the most rows to read.
    pub max: Option<u64>,
    /// `--skip`: rows to skip before reading, to page through a large table with `max`.
    pub skip: Option<u64>,
    /// `--exclude`: columns left out of the seeder.
    pub exclude: Vec<String>,
    /// `--orderby`: a column to sort by. It must exist in the table.
    pub order_by: Option<String>,
    /// `--direction`: the sort direction.
    pub direction: SortDirection,
    /// `--where`: a SQL condition that is added to the query as written. Only pass text you trust: it is not
    /// bound as a parameter.
    pub where_clause: Option<String>,
}

fn database_error(error: impl fmt::Display) -> Error {
    Error::Database(error.to_string())
}

fn open(connection: Option<&str>) -> Result<AnyConnection> {
    match connection {
        Some(name) => db::connection(name),
        None => db::default_connection(),
    }
    .map_err(database_error)
}

/// The names of the tables of a connection, for `iseed` without arguments.
///
/// # Errors
///
/// Returns [`Error::Database`] when the connection is unknown or the query fails.
pub async fn list_tables(connection: Option<&str>) -> Result<Vec<String>> {
    let tables = open(connection)?.schema().tables().await.map_err(database_error)?;

    Ok(tables.into_iter().map(|table| table.name).collect())
}

/// One row, read without knowing its columns.
struct RawRow(Vec<SeedValue>);

impl FromRow for RawRow {
    fn from_row(row: &AnyRow) -> ::laravel::Result<Self> {
        (0..row.len())
            .map(|index| read_cell(row, index))
            .collect::<std::result::Result<Vec<_>, _>>()
            .map(Self)
            .map_err(|error| ::laravel::Error::new(500, error))
    }
}

#[allow(unused_variables)]
fn read_cell(row: &AnyRow, index: usize) -> Result<SeedValue> {
    match row {
        #[cfg(feature = "sqlite")]
        AnyRow::Sqlite(native) => sqlite_cell(native, index),
        #[cfg(feature = "postgres")]
        AnyRow::Postgres(native) => postgres_cell(row, native, index),
        #[cfg(feature = "mysql")]
        AnyRow::MySql(native) => mysql_cell(row, native, index),
        _ => Err(Error::Database(
            "this database backend is not enabled in laravel-seed-generator; enable its cargo feature".to_owned(),
        )),
    }
}

/// SQLite stores a type per value, not per column, so the value decides.
#[cfg(feature = "sqlite")]
fn sqlite_cell(native: &::laravel::db::sqlx::sqlite::SqliteRow, index: usize) -> Result<SeedValue> {
    let kind = {
        let raw = native.try_get_raw(index).map_err(database_error)?;
        if raw.is_null() {
            return Ok(SeedValue::Null(ValueKind::Text));
        }
        raw.type_info().name().to_owned()
    };
    let get = |error: ::laravel::db::sqlx::Error| database_error(error);

    match kind.as_str() {
        "INTEGER" => native.try_get::<i64, _>(index).map(SeedValue::Int).map_err(get),
        "REAL" => native.try_get::<f64, _>(index).map(SeedValue::Float).map_err(get),
        "BLOB" => native.try_get::<Vec<u8>, _>(index).map(SeedValue::Bytes).map_err(get),
        _ => native
            .try_get::<String, _>(index)
            .map(SeedValue::Text)
            .or_else(|_| native.try_get::<i64, _>(index).map(SeedValue::Int))
            .or_else(|_| native.try_get::<f64, _>(index).map(SeedValue::Float))
            .or_else(|_| native.try_get::<Vec<u8>, _>(index).map(SeedValue::Bytes))
            .map_err(get),
    }
}

/// An `f32` column read as the shortest `f64` that prints the same, so `0.1` stays `0.1`.
#[cfg(any(feature = "postgres", feature = "mysql"))]
fn single_precision(value: f32) -> SeedValue {
    SeedValue::Float(value.to_string().parse().unwrap_or_else(|_| f64::from(value)))
}

#[cfg(feature = "postgres")]
fn postgres_cell(row: &AnyRow, native: &::laravel::db::sqlx::postgres::PgRow, index: usize) -> Result<SeedValue> {
    use ::laravel::numeric::Decimal;
    use ::laravel::time::{Timestamp, civil};

    let kind = {
        let raw = native.try_get_raw(index).map_err(database_error)?;
        if raw.is_null() {
            return Ok(SeedValue::Null(ValueKind::Text));
        }
        raw.type_info().name().to_owned()
    };
    let cell = match kind.as_str() {
        "BOOL" => SeedValue::Bool(row.try_get(index)?),
        "INT2" | "INT4" | "INT8" => SeedValue::Int(row.try_get(index)?),
        "FLOAT4" => single_precision(row.try_get(index)?),
        "FLOAT8" => SeedValue::Float(row.try_get(index)?),
        "NUMERIC" => SeedValue::Decimal(row.try_get::<Decimal>(index)?.to_string()),
        "TIMESTAMPTZ" => SeedValue::Timestamp(row.try_get::<Timestamp>(index)?.to_string()),
        "TIMESTAMP" => SeedValue::DateTime(row.try_get::<civil::DateTime>(index)?.to_string()),
        "DATE" => SeedValue::Date(row.try_get::<civil::Date>(index)?.to_string()),
        "TIME" => SeedValue::Time(row.try_get::<civil::Time>(index)?.to_string()),
        "UUID" => SeedValue::Uuid(row.try_get::<::laravel::str::Uuid>(index)?.to_string()),
        "BYTEA" => SeedValue::Bytes(row.try_get(index)?),
        "JSON" | "JSONB" => SeedValue::Json(row.try_get::<serde_json::Value>(index)?.to_string()),
        _ => SeedValue::Text(row.try_get(index)?),
    };

    Ok(cell)
}

#[cfg(feature = "mysql")]
fn mysql_cell(row: &AnyRow, native: &::laravel::db::sqlx::mysql::MySqlRow, index: usize) -> Result<SeedValue> {
    use ::laravel::numeric::Decimal;
    use ::laravel::time::{Timestamp, civil};

    let kind = {
        let raw = native.try_get_raw(index).map_err(database_error)?;
        if raw.is_null() {
            return Ok(SeedValue::Null(ValueKind::Text));
        }
        raw.type_info().name().to_owned()
    };
    let cell = match kind.as_str() {
        kind if kind.contains("UNSIGNED") => {
            let value: u64 = row.try_get(index)?;
            i64::try_from(value).map_or(SeedValue::UInt(value), SeedValue::Int)
        }
        "BOOLEAN" => SeedValue::Bool(row.try_get(index)?),
        kind if kind.ends_with("INT") || kind == "YEAR" => SeedValue::Int(row.try_get(index)?),
        "FLOAT" => single_precision(row.try_get(index)?),
        "DOUBLE" => SeedValue::Float(row.try_get(index)?),
        "DECIMAL" => SeedValue::Decimal(row.try_get::<Decimal>(index)?.to_string()),
        "TIMESTAMP" => SeedValue::Timestamp(row.try_get::<Timestamp>(index)?.to_string()),
        "DATETIME" => SeedValue::DateTime(row.try_get::<civil::DateTime>(index)?.to_string()),
        "DATE" => SeedValue::Date(row.try_get::<civil::Date>(index)?.to_string()),
        "TIME" => SeedValue::Time(row.try_get::<civil::Time>(index)?.to_string()),
        "JSON" => SeedValue::Json(row.try_get::<serde_json::Value>(index)?.to_string()),
        "BLOB" | "TINYBLOB" | "MEDIUMBLOB" | "LONGBLOB" | "BINARY" | "VARBINARY" => {
            SeedValue::Bytes(row.try_get(index)?)
        }
        _ => SeedValue::Text(row.try_get(index)?),
    };

    Ok(cell)
}

/// The kind of value a column holds, from the type name the database reports. It types `NULL`s and spots booleans
/// that SQLite stores as integers.
fn declared_kind(type_name: &str) -> ValueKind {
    let name = type_name.trim().to_ascii_lowercase();
    let word = |needle: &str| name.contains(needle);

    if word("bool") || name == "tinyint(1)" {
        ValueKind::Bool
    } else if word("int") || word("serial") || name == "year" {
        ValueKind::Int
    } else if word("real") || word("float") || word("double") {
        ValueKind::Float
    } else if word("decimal") || word("numeric") {
        ValueKind::Decimal
    } else if word("blob") || word("bytea") || word("binary") {
        ValueKind::Bytes
    } else if word("timestamptz") || (word("with time zone") && word("timestamp")) || name == "timestamp" {
        ValueKind::Timestamp
    } else if word("datetime") || word("timestamp") {
        ValueKind::DateTime
    } else if name == "date" {
        ValueKind::Date
    } else if name.starts_with("time") {
        ValueKind::Time
    } else if word("json") {
        ValueKind::Json
    } else if word("uuid") {
        ValueKind::Uuid
    } else {
        ValueKind::Text
    }
}

/// Give a raw cell the type its column declares.
fn typed(cell: SeedValue, declared: ValueKind) -> SeedValue {
    match cell {
        SeedValue::Null(_) => SeedValue::Null(declared),
        SeedValue::Int(0) if declared == ValueKind::Bool => SeedValue::Bool(false),
        SeedValue::Int(1) if declared == ValueKind::Bool => SeedValue::Bool(true),
        other => other,
    }
}

/// Read a table into rows, honoring the options.
///
/// # Errors
///
/// Returns [`Error::TableNotFound`] when the table does not exist, and [`Error::Database`] when the connection is
/// unknown, `order_by` is not a column, or the query fails.
pub async fn read_table(table: &str, options: &ReadOptions) -> Result<TableData> {
    let connection = open(options.connection.as_deref())?;
    if !connection.schema().has_table(table).await.map_err(database_error)? {
        return Err(Error::TableNotFound(table.to_owned()));
    }
    let columns = connection.schema().columns(table).await.map_err(database_error)?;

    if let Some(order_by) = &options.order_by
        && !columns.iter().any(|column| &column.name == order_by)
    {
        return Err(Error::InvalidName {
            name: order_by.clone(),
            reason: "it is not a column of the table",
        });
    }
    let selected: Vec<_> = columns
        .iter()
        .filter(|column| !options.exclude.iter().any(|excluded| excluded == &column.name))
        .collect();
    if selected.is_empty() {
        return Err(Error::InvalidName {
            name: table.to_owned(),
            reason: "no columns are left after `exclude`",
        });
    }

    let mut query = db::table(table).select(selected.iter().map(|column| col(&column.name)).collect::<Vec<_>>());
    if let Some(name) = &options.connection {
        query = query.connection(name);
    }
    if let Some(clause) = options
        .where_clause
        .as_deref()
        .filter(|clause| !clause.trim().is_empty())
    {
        query = query.filter(db::raw!(db::sqlx::AssertSqlSafe(clause.to_owned())));
    }
    if let Some(order_by) = &options.order_by {
        query = query.order_by(match options.direction {
            SortDirection::Asc => col(order_by).asc(),
            SortDirection::Desc => col(order_by).desc(),
        });
    }
    if let Some(max) = options.max {
        query = query.limit(max);
    }
    if let Some(skip) = options.skip {
        query = query.offset(skip);
    }

    let kinds: Vec<_> = selected.iter().map(|column| declared_kind(&column.type_name)).collect();
    let rows = query.get::<RawRow>().await.map_err(database_error)?;

    Ok(TableData {
        table: table.to_owned(),
        columns: selected.iter().map(|column| column.name.clone()).collect(),
        rows: rows
            .into_iter()
            .map(|RawRow(cells)| {
                cells
                    .into_iter()
                    .zip(&kinds)
                    .map(|(cell, kind)| typed(cell, *kind))
                    .collect()
            })
            .collect(),
    })
}

/// Read a table and write its seeder: [`read_table`] followed by [`generate_seeder`].
///
/// # Errors
///
/// Returns the errors of both steps.
pub async fn generate_table(table: &str, read: &ReadOptions, seeder: &SeederOptions) -> Result<GeneratedSeeder> {
    let data = read_table(table, read).await?;

    generate_seeder(&data, seeder)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declared_types_map_to_kinds() {
        for (declared, kind) in [
            ("integer", ValueKind::Int),
            ("bigint unsigned", ValueKind::Int),
            ("boolean", ValueKind::Bool),
            ("tinyint(1)", ValueKind::Bool),
            ("varchar(255)", ValueKind::Text),
            ("TEXT", ValueKind::Text),
            ("real", ValueKind::Float),
            ("double precision", ValueKind::Float),
            ("numeric(8,2)", ValueKind::Decimal),
            ("decimal(8, 2)", ValueKind::Decimal),
            ("blob", ValueKind::Bytes),
            ("bytea", ValueKind::Bytes),
            ("date", ValueKind::Date),
            ("time", ValueKind::Time),
            ("datetime", ValueKind::DateTime),
            ("timestamp without time zone", ValueKind::DateTime),
            ("timestamp with time zone", ValueKind::Timestamp),
            ("timestamp", ValueKind::Timestamp),
            ("jsonb", ValueKind::Json),
            ("uuid", ValueKind::Uuid),
        ] {
            assert_eq!(declared_kind(declared), kind, "{declared}");
        }
    }

    #[test]
    fn directions_parse() {
        assert_eq!("DESC".parse::<SortDirection>().ok(), Some(SortDirection::Desc));
        assert_eq!("".parse::<SortDirection>().ok(), Some(SortDirection::Asc));
        assert!("sideways".parse::<SortDirection>().is_err());
    }
}
