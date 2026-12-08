//! The reader against real PostgreSQL and MySQL or MariaDB servers: one column per type the reader maps, a row of
//! values and a row of `NULL`s, each cell checked exactly.
//!
//! The servers are not started here. Set `SEED_TEST_POSTGRES_URL` (needs the `postgres` feature) and
//! `SEED_TEST_MARIADB_URL` (needs the `mysql` feature) to a disposable database to run them; without a variable the
//! matching test prints a note and passes. Each test creates and drops its own table.
#![cfg(all(feature = "laravel", any(feature = "postgres", feature = "mysql")))]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use laravel::Application;
use laravel::config::database::ConnectionConfig;
use laravel::db;
use laravel_seed_generator::{ReadOptions, SeedValue, ValueKind, read_table};

/// A scratch directory that is the application's base path.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "laravel-seed-generator-servers-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&path).expect("the scratch directory should be creatable");
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The URL in `variable`, or `None` after printing why the test is skipped.
fn server_url(variable: &str) -> Option<String> {
    let url = std::env::var(variable).ok().filter(|url| !url.trim().is_empty());
    if url.is_none() {
        eprintln!("skipped: set {variable} to a disposable database to run this test");
    }
    url
}

fn application(base: &Path, url: String) -> Application {
    Application::configure()
        .for_testing(base)
        .with_config(move |config, _| {
            config.database.default = "server".into();
            config
                .database
                .connections
                .insert("server".into(), ConnectionConfig::new(url.clone()));
        })
        .create()
}

async fn run(sql: &str) -> laravel::Result<()> {
    db::default_connection()?
        .query(db::AssertSqlSafe(sql.to_owned()))
        .statement()
        .await?;
    Ok(())
}

/// Create `table` with `create`, fill it with `insert`, read it, drop it, and compare the rows cell by cell.
async fn check(
    table: &str,
    create: &str,
    insert: &str,
    columns: &[&str],
    expected: &[Vec<SeedValue>],
) -> laravel::Result<()> {
    run(&format!("DROP TABLE IF EXISTS {table}")).await?;
    run(create).await?;
    run(insert).await?;
    let mut options = ReadOptions::default();
    options.order_by = Some("id".into());
    let data = read_table(table, &options).await;
    run(&format!("DROP TABLE {table}")).await?;
    let data = data.map_err(|error| laravel::Error::new(500, error))?;

    assert_eq!(data.columns, columns);
    assert_eq!(data.rows.len(), expected.len());
    for (row, (actual, expected)) in data.rows.iter().zip(expected).enumerate() {
        for ((column, actual), expected) in columns.iter().zip(actual).zip(expected) {
            assert_eq!(actual, expected, "row {row}, column `{column}`");
        }
    }
    Ok(())
}

#[cfg(feature = "postgres")]
#[tokio::test]
async fn postgres_columns_read_as_their_types() -> laravel::Result<()> {
    let Some(url) = server_url("SEED_TEST_POSTGRES_URL") else {
        return Ok(());
    };
    let base = Scratch::new();
    let app = application(&base.0, url);

    app.scope(async || {
        let columns = [
            "id", "flag", "small", "num", "big", "single", "double", "amount", "stamped", "local", "day", "clock",
            "token", "data", "doc", "docb", "name", "body", "code",
        ];
        let values = vec![
            SeedValue::Int(1),
            SeedValue::Bool(true),
            SeedValue::Int(-32768),
            SeedValue::Int(2_147_483_647),
            SeedValue::Int(i64::MIN),
            SeedValue::Float(0.1),
            SeedValue::Float(1e300),
            SeedValue::Decimal("19.99".into()),
            SeedValue::Timestamp("2024-02-29T15:30:00.123456Z".into()),
            SeedValue::DateTime("2024-02-29T15:30:00".into()),
            SeedValue::Date("2024-02-29".into()),
            SeedValue::Time("23:59:58.5".into()),
            SeedValue::Uuid("0190a5e2-7c1b-7d3e-8f00-123456789abc".into()),
            SeedValue::Bytes(vec![0, 1, 255]),
            SeedValue::Json(r#"{"a":[1,"x"]}"#.into()),
            SeedValue::Json(r#"{"b":true}"#.into()),
            SeedValue::Text("Özkan 日本語".into()),
            SeedValue::Text("long text".into()),
            SeedValue::Text("ab ".into()),
        ];
        let nulls = vec![
            SeedValue::Int(2),
            SeedValue::Null(ValueKind::Bool),
            SeedValue::Null(ValueKind::Int),
            SeedValue::Null(ValueKind::Int),
            SeedValue::Null(ValueKind::Int),
            SeedValue::Null(ValueKind::Float),
            SeedValue::Null(ValueKind::Float),
            SeedValue::Null(ValueKind::Decimal),
            SeedValue::Null(ValueKind::Timestamp),
            SeedValue::Null(ValueKind::DateTime),
            SeedValue::Null(ValueKind::Date),
            SeedValue::Null(ValueKind::Time),
            SeedValue::Null(ValueKind::Uuid),
            SeedValue::Null(ValueKind::Bytes),
            SeedValue::Null(ValueKind::Json),
            SeedValue::Null(ValueKind::Json),
            SeedValue::Null(ValueKind::Text),
            SeedValue::Null(ValueKind::Text),
            SeedValue::Null(ValueKind::Text),
        ];

        check(
            "seed_generator_types",
            "CREATE TABLE seed_generator_types (
                id integer PRIMARY KEY,
                flag boolean,
                small smallint,
                num integer,
                big bigint,
                single real,
                double double precision,
                amount numeric(10, 2),
                stamped timestamp(6) with time zone,
                local timestamp(0) without time zone,
                day date,
                clock time without time zone,
                token uuid,
                data bytea,
                doc json,
                docb jsonb,
                name varchar(50),
                body text,
                code char(3)
            )",
            "INSERT INTO seed_generator_types VALUES
                (1, true, -32768, 2147483647, -9223372036854775808, 0.1, 1e300, 19.99,
                 '2024-02-29 15:30:00.123456+00', '2024-02-29 15:30:00', '2024-02-29', '23:59:58.5',
                 '0190a5e2-7c1b-7d3e-8f00-123456789abc', '\\x0001ff', '{\"a\":[1,\"x\"]}', '{\"b\":true}',
                 'Özkan 日本語', 'long text', 'ab'),
                (2, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL,
                 NULL, NULL)",
            &columns,
            &[values, nulls],
        )
        .await
    })
    .await
}

#[cfg(feature = "mysql")]
#[tokio::test]
async fn mariadb_columns_read_as_their_types() -> laravel::Result<()> {
    let Some(url) = server_url("SEED_TEST_MARIADB_URL") else {
        return Ok(());
    };
    let base = Scratch::new();
    let app = application(&base.0, url);

    app.scope(async || {
        let columns = [
            "id", "flag", "small", "num", "big", "huge", "single", "double", "amount", "stamped", "local", "day",
            "clock", "data", "doc", "name", "body", "code", "status",
        ];
        let values = vec![
            SeedValue::Int(1),
            SeedValue::Bool(true),
            SeedValue::Int(-32768),
            SeedValue::Int(2_147_483_647),
            SeedValue::Int(i64::MIN),
            SeedValue::UInt(u64::MAX),
            SeedValue::Float(0.1),
            SeedValue::Float(1e300),
            SeedValue::Decimal("19.99".into()),
            SeedValue::Timestamp("2024-02-29T15:30:00Z".into()),
            SeedValue::DateTime("2024-02-29T15:30:00.123456".into()),
            SeedValue::Date("2024-02-29".into()),
            SeedValue::Time("23:59:58".into()),
            SeedValue::Bytes(vec![0, 1, 255]),
            SeedValue::Json(r#"{"a":[1,"x"]}"#.into()),
            SeedValue::Text("Özkan 日本語".into()),
            SeedValue::Text("long text".into()),
            SeedValue::Text("ab".into()),
            SeedValue::Text("live".into()),
        ];
        let nulls = vec![
            SeedValue::Int(2),
            SeedValue::Null(ValueKind::Bool),
            SeedValue::Null(ValueKind::Int),
            SeedValue::Null(ValueKind::Int),
            SeedValue::Null(ValueKind::Int),
            SeedValue::Null(ValueKind::Int),
            SeedValue::Null(ValueKind::Float),
            SeedValue::Null(ValueKind::Float),
            SeedValue::Null(ValueKind::Decimal),
            SeedValue::Null(ValueKind::Timestamp),
            SeedValue::Null(ValueKind::DateTime),
            SeedValue::Null(ValueKind::Date),
            SeedValue::Null(ValueKind::Time),
            SeedValue::Null(ValueKind::Bytes),
            SeedValue::Null(ValueKind::Json),
            SeedValue::Null(ValueKind::Text),
            SeedValue::Null(ValueKind::Text),
            SeedValue::Null(ValueKind::Text),
            SeedValue::Null(ValueKind::Text),
        ];

        check(
            "seed_generator_types",
            "CREATE TABLE seed_generator_types (
                id INT PRIMARY KEY,
                flag TINYINT(1),
                small SMALLINT,
                num INT,
                big BIGINT,
                huge BIGINT UNSIGNED,
                single FLOAT,
                `double` DOUBLE,
                amount DECIMAL(10, 2),
                stamped TIMESTAMP NULL,
                local DATETIME(6),
                day DATE,
                clock TIME,
                data BLOB,
                doc JSON,
                name VARCHAR(50),
                body TEXT,
                code CHAR(3),
                status ENUM('draft', 'live')
            ) DEFAULT CHARSET = utf8mb4",
            "INSERT INTO seed_generator_types VALUES
                (1, 1, -32768, 2147483647, -9223372036854775808, 18446744073709551615, 0.1, 1e300, 19.99,
                 '2024-02-29 15:30:00', '2024-02-29 15:30:00.123456', '2024-02-29', '23:59:58',
                 X'0001FF', '{\"a\":[1,\"x\"]}', 'Özkan 日本語', 'long text', 'ab', 'live'),
                (2, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL,
                 NULL, NULL)",
            &columns,
            &[values, nulls],
        )
        .await
    })
    .await
}
