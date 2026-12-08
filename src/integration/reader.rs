//! Reads a table through the framework's database layer and turns it into a [`TableData`].

use std::fmt;
use std::str::FromStr;

use ::laravel::db::schema::Column;
use ::laravel::db::{self, AssertSqlSafe, Connection, Row, col};

use crate::error::{Error, Result};
use crate::generator::{GeneratedSeeder, SeederOptions, TableData, generate_seeder};
use crate::value::{SeedValue, ValueKind};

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

fn open(connection: Option<&str>) -> Result<Connection> {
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

/// How the cells of one column are read: from the connection's database and the type the column declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CellType {
    /// SQLite stores a type per value, not per column, so each value decides.
    PerValue,
    Bool,
    Int,
    /// An unsigned integer: an `Int` when it fits in `i64`, a `UInt` otherwise.
    UInt,
    /// A single-precision float.
    Float4,
    Float8,
    Decimal,
    Timestamp,
    DateTime,
    Date,
    Time,
    Uuid,
    Bytes,
    Json,
    Text,
}

/// A declared type name in lower case, without its `(...)` modifiers and with single spaces, so
/// `timestamp(0) without time zone` reads `timestamp without time zone` and `decimal(8,2)` reads `decimal`.
fn base_type_name(type_name: &str) -> String {
    let mut name = String::with_capacity(type_name.len());
    let mut depth = 0_usize;
    for character in type_name.chars() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => name.extend(character.to_lowercase()),
            _ => {}
        }
    }

    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn cell_type(driver: db::Driver, type_name: &str) -> CellType {
    match driver {
        db::Driver::Sqlite => CellType::PerValue,
        db::Driver::Postgres => postgres_cell_type(type_name),
        db::Driver::MySql | db::Driver::MariaDb => mysql_cell_type(type_name),
    }
}

/// A PostgreSQL column's cell type, from the name `format_type` gives it.
fn postgres_cell_type(type_name: &str) -> CellType {
    match base_type_name(type_name).as_str() {
        "boolean" => CellType::Bool,
        "smallint" | "integer" | "bigint" => CellType::Int,
        "real" => CellType::Float4,
        "double precision" => CellType::Float8,
        "numeric" => CellType::Decimal,
        "timestamp with time zone" => CellType::Timestamp,
        "timestamp without time zone" => CellType::DateTime,
        "date" => CellType::Date,
        "time without time zone" => CellType::Time,
        "uuid" => CellType::Uuid,
        "bytea" => CellType::Bytes,
        "json" | "jsonb" => CellType::Json,
        _ => CellType::Text,
    }
}

/// A MySQL or MariaDB column's cell type, from its `column_type`, such as `int unsigned` or `tinyint(1)`.
fn mysql_cell_type(type_name: &str) -> CellType {
    let name = base_type_name(type_name);
    let mut words = name.split(' ');
    let base = words.next().unwrap_or_default();
    let unsigned = words.any(|word| word == "unsigned");
    let integer = base.ends_with("int") || base == "integer";

    if type_name.trim().to_ascii_lowercase().starts_with("tinyint(1)") || matches!(base, "bool" | "boolean") {
        CellType::Bool
    } else if integer && unsigned {
        CellType::UInt
    } else if integer || base == "year" {
        CellType::Int
    } else {
        match base {
            "float" => CellType::Float4,
            "double" | "real" => CellType::Float8,
            "decimal" | "numeric" => CellType::Decimal,
            "timestamp" => CellType::Timestamp,
            "datetime" => CellType::DateTime,
            "date" => CellType::Date,
            "time" => CellType::Time,
            "json" => CellType::Json,
            "blob" | "tinyblob" | "mediumblob" | "longblob" | "binary" | "varbinary" => CellType::Bytes,
            _ => CellType::Text,
        }
    }
}

/// Read one cell as its column's type.
fn read_cell(row: &Row, index: usize, cell_type: CellType) -> Result<SeedValue> {
    use ::laravel::numeric::Decimal;
    use ::laravel::time::{Timestamp, civil};

    /// The cell as `T`, or a typed `NULL`.
    fn cell<T: db::Decode>(row: &Row, index: usize, value: impl FnOnce(T) -> SeedValue) -> Result<SeedValue> {
        Ok(row
            .try_get::<Option<T>>(index)?
            .map_or(SeedValue::Null(ValueKind::Text), value))
    }

    match cell_type {
        CellType::PerValue => per_value_cell(row, index),
        CellType::Bool => cell(row, index, SeedValue::Bool),
        CellType::Int => cell(row, index, SeedValue::Int),
        CellType::UInt => cell(row, index, |value: u64| {
            i64::try_from(value).map_or(SeedValue::UInt(value), SeedValue::Int)
        }),
        CellType::Float4 => cell(row, index, single_precision),
        CellType::Float8 => cell(row, index, SeedValue::Float),
        CellType::Decimal => cell(row, index, |value: Decimal| SeedValue::Decimal(value.to_string())),
        CellType::Timestamp => cell(row, index, |value: Timestamp| SeedValue::Timestamp(value.to_string())),
        CellType::DateTime => cell(row, index, |value: civil::DateTime| {
            SeedValue::DateTime(value.to_string())
        }),
        CellType::Date => cell(row, index, |value: civil::Date| SeedValue::Date(value.to_string())),
        CellType::Time => cell(row, index, |value: civil::Time| SeedValue::Time(value.to_string())),
        CellType::Uuid => cell(row, index, |value: ::laravel::str::Uuid| {
            SeedValue::Uuid(value.to_string())
        }),
        CellType::Bytes => cell(row, index, SeedValue::Bytes),
        CellType::Json => cell(row, index, |value: serde_json::Value| {
            SeedValue::Json(value.to_string())
        }),
        CellType::Text => cell(row, index, SeedValue::Text),
    }
}

/// A SQLite cell, typed by the value it stores. Each decode accepts only its own storage class except that a float
/// also reads an integer and bytes also read text, so integers and text are tried first.
fn per_value_cell(row: &Row, index: usize) -> Result<SeedValue> {
    if let Ok(value) = row.try_get::<Option<i64>>(index) {
        return Ok(value.map_or(SeedValue::Null(ValueKind::Text), SeedValue::Int));
    }
    if let Ok(Some(value)) = row.try_get::<Option<String>>(index) {
        return Ok(SeedValue::Text(value));
    }
    if let Ok(Some(value)) = row.try_get::<Option<f64>>(index) {
        return Ok(SeedValue::Float(value));
    }

    Ok(SeedValue::Bytes(row.try_get(index)?))
}

/// An `f32` column read as the shortest `f64` that prints the same, so `0.1` stays `0.1`.
fn single_precision(value: f32) -> SeedValue {
    SeedValue::Float(value.to_string().parse().unwrap_or_else(|_| f64::from(value)))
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

/// The columns among `selected` that MariaDB declared as `json`. MariaDB stores such a column as `longtext` with a
/// `json_valid` check, so its `column_type` does not say JSON; the check does, as Laravel's MariaDB grammar reads it.
/// MySQL reports `json` itself, so only a `longtext` column on a MariaDB server needs the lookup.
async fn mariadb_json_columns(connection: &Connection, table: &str, selected: &[&Column]) -> Result<Vec<String>> {
    let longtext = selected
        .iter()
        .any(|column| base_type_name(&column.type_name) == "longtext");
    let mariadb = match connection.driver() {
        db::Driver::MariaDb => true,
        db::Driver::MySql if longtext => connection
            .server_version()
            .await
            .map_err(database_error)?
            .to_ascii_lowercase()
            .contains("mariadb"),
        db::Driver::MySql | db::Driver::Postgres | db::Driver::Sqlite => false,
    };
    if !(mariadb && longtext) {
        return Ok(Vec::new());
    }
    let (schema, name) = match table.rsplit_once('.') {
        Some((schema, name)) => (Some(schema.to_owned()), name.to_owned()),
        None => (None, table.to_owned()),
    };

    connection
        .query(
            "select c.column_name from information_schema.columns c \
             where c.table_schema = coalesce(?, database()) and c.table_name = ? and exists ( \
             select 1 from information_schema.check_constraints k where k.constraint_schema = c.table_schema \
             and k.table_name = c.table_name and k.check_clause = concat('json_valid(`', c.column_name, '`)'))",
        )
        .bind(schema)
        .bind(name)
        .select_as::<String>()
        .await
        .map_err(database_error)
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
        query = query.filter(db::raw!(AssertSqlSafe(clause.to_owned())));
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

    let driver = connection.driver();
    let json_columns = mariadb_json_columns(&connection, table, &selected).await?;
    let type_names: Vec<_> = selected
        .iter()
        .map(|column| {
            if json_columns.contains(&column.name) {
                "json"
            } else {
                column.type_name.as_str()
            }
        })
        .collect();
    let types: Vec<_> = type_names.iter().map(|name| cell_type(driver, name)).collect();
    let kinds: Vec<_> = type_names.iter().map(|name| declared_kind(name)).collect();
    let rows = query.into_query().select().await.map_err(database_error)?;

    Ok(TableData {
        table: table.to_owned(),
        columns: selected.iter().map(|column| column.name.clone()).collect(),
        rows: rows
            .iter()
            .map(|row| {
                types
                    .iter()
                    .zip(&kinds)
                    .enumerate()
                    .map(|(index, (cell_type, kind))| Ok(typed(read_cell(row, index, *cell_type)?, *kind)))
                    .collect::<Result<Vec<_>>>()
            })
            .collect::<Result<Vec<_>>>()?,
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
    fn declared_types_map_to_cell_types() {
        for (declared, cell) in [
            ("boolean", CellType::Bool),
            ("integer", CellType::Int),
            ("bigint", CellType::Int),
            ("real", CellType::Float4),
            ("double precision", CellType::Float8),
            ("numeric(8,2)", CellType::Decimal),
            ("timestamp(0) with time zone", CellType::Timestamp),
            ("timestamp(0) without time zone", CellType::DateTime),
            ("date", CellType::Date),
            ("time without time zone", CellType::Time),
            ("uuid", CellType::Uuid),
            ("bytea", CellType::Bytes),
            ("jsonb", CellType::Json),
            ("character varying(255)", CellType::Text),
        ] {
            assert_eq!(cell_type(db::Driver::Postgres, declared), cell, "PostgreSQL {declared}");
        }
        for (declared, cell) in [
            ("tinyint(1)", CellType::Bool),
            ("int", CellType::Int),
            ("year", CellType::Int),
            ("bigint unsigned", CellType::UInt),
            ("bigint(20) unsigned", CellType::UInt),
            ("float", CellType::Float4),
            ("double", CellType::Float8),
            ("decimal(8,2)", CellType::Decimal),
            ("timestamp", CellType::Timestamp),
            ("datetime", CellType::DateTime),
            ("date", CellType::Date),
            ("time", CellType::Time),
            ("json", CellType::Json),
            ("varbinary(16)", CellType::Bytes),
            ("longtext", CellType::Text),
            ("enum('a','b')", CellType::Text),
        ] {
            assert_eq!(cell_type(db::Driver::MySql, declared), cell, "MySQL {declared}");
        }
        assert_eq!(cell_type(db::Driver::Sqlite, "integer"), CellType::PerValue);
    }

    #[test]
    fn directions_parse() {
        assert_eq!("DESC".parse::<SortDirection>().ok(), Some(SortDirection::Desc));
        assert_eq!("".parse::<SortDirection>().ok(), Some(SortDirection::Asc));
        assert!("sideways".parse::<SortDirection>().is_err());
    }
}
