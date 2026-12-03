//! The core generator: rows in, seeder source out. No database and no framework runtime.

mod support;

use laravel_seed_generator::register::{NEW_MODULE, add_call, add_module};
use laravel_seed_generator::{BlobFormat, Error, SeedValue, SeederOptions, TableData, ValueKind, generate_seeder};

// The snapshot is compiled, which proves the generated code builds. It is never run.
#[rustfmt::skip]
#[path = "snapshots/all_types_table_seeder.rs"]
#[allow(dead_code)]
mod all_types_table_seeder;
#[rustfmt::skip]
#[path = "snapshots/options_table_seeder.rs"]
#[allow(dead_code)]
mod options_table_seeder;
#[rustfmt::skip]
#[path = "snapshots/reporting_orders_table_seeder.rs"]
#[allow(dead_code)]
mod reporting_orders_table_seeder;

/// Dispatched by the `options` snapshot.
#[derive(laravel::event::Event)]
pub struct SeedingStarted;

/// Dispatched by the `options` snapshot.
#[derive(laravel::event::Event)]
pub struct SeedingFinished;

fn all_types() -> TableData {
    TableData::new(
        "all_types",
        [
            "id", "flag", "big", "ratio", "price", "name", "blob", "day", "at", "local", "stamp", "doc", "uuid",
        ],
    )
    .row([
        SeedValue::Int(1),
        SeedValue::Bool(true),
        SeedValue::UInt(u64::MAX),
        SeedValue::Float(0.1),
        SeedValue::Decimal("19.99".into()),
        SeedValue::Text("He said \"hi\"\\ path\nnew line\ttab 'single' {{table}} #[seeder]".into()),
        SeedValue::Bytes(vec![0, 1, 2, 254, 255]),
        SeedValue::Date("2024-02-29".into()),
        SeedValue::Time("15:30:00".into()),
        SeedValue::DateTime("2024-02-29T15:30:00".into()),
        SeedValue::Timestamp("2024-02-29T15:30:00Z".into()),
        SeedValue::Json("{\"a\":[1,2,{\"b\":null}]}".into()),
        SeedValue::Uuid("67e55044-10b1-426f-9247-bb680e5fe0c8".into()),
    ])
    .row([
        SeedValue::Int(-9_223_372_036_854_775_807),
        SeedValue::Bool(false),
        SeedValue::Null(ValueKind::UInt),
        SeedValue::Float(f64::INFINITY),
        SeedValue::Null(ValueKind::Decimal),
        SeedValue::Text("Özkan Özcan çğış 日本語 😀".into()),
        SeedValue::Bytes(Vec::new()),
        SeedValue::Null(ValueKind::Date),
        SeedValue::Null(ValueKind::Time),
        SeedValue::Null(ValueKind::DateTime),
        SeedValue::Null(ValueKind::Timestamp),
        SeedValue::Null(ValueKind::Json),
        SeedValue::Null(ValueKind::Uuid),
    ])
}

#[test]
fn every_value_kind_is_written_and_the_output_matches_the_snapshot() -> laravel_seed_generator::Result<()> {
    let seeder = generate_seeder(&all_types(), &SeederOptions::default())?;

    assert_eq!(seeder.name, "all_types_table_seeder");
    support::assert_snapshot("all_types_table_seeder", &seeder.source);
    Ok(())
}

#[test]
fn an_empty_table_only_deletes() -> laravel_seed_generator::Result<()> {
    let seeder = generate_seeder(&TableData::new("logs", ["id"]), &SeederOptions::default())?;

    assert_eq!(
        seeder.source,
        "use laravel::db::{self, seeder};\n\n/// Auto generated seed file for the `logs` table.\n#[seeder]\npub async fn logs_table_seeder() -> \
         laravel::Result<()> {\n    db::table(\"logs\").delete().await?;\n\n    Ok(())\n}\n"
    );
    Ok(())
}

#[test]
fn rows_are_chunked_and_wide_tables_get_smaller_chunks() -> laravel_seed_generator::Result<()> {
    let mut data = TableData::new("numbers", ["n"]);
    for n in 0..5 {
        data = data.row([SeedValue::Int(n)]);
    }
    let mut options = SeederOptions::default();
    options.chunk_size = 2;
    let source = generate_seeder(&data, &options)?.source;
    assert_eq!(source.matches(".insert([").count(), 3);
    assert_eq!(source.matches("db::table(\"numbers\").delete()").count(), 1);

    // 20,000 columns of one row each can never share a statement: the parameter limit is 32,766.
    let columns: Vec<String> = (0..20_000).map(|n| format!("c{n}")).collect();
    let wide = TableData::new("wide", columns.clone())
        .row(columns.iter().map(|_| SeedValue::Int(1)))
        .row(columns.iter().map(|_| SeedValue::Int(2)));
    let source = generate_seeder(&wide, &SeederOptions::default())?.source;
    assert_eq!(source.matches(".insert([").count(), 2);
    Ok(())
}

#[test]
fn the_connection_prefix_and_suffix_shape_the_output() -> laravel_seed_generator::Result<()> {
    let mut options = SeederOptions::default();
    options.connection = Some("reporting".into());
    options.prefix = Some("Customized".into());
    options.suffix = Some("Backup".into());
    let seeder = generate_seeder(&TableData::new("users", ["id"]).row([SeedValue::Int(1)]), &options)?;

    assert_eq!(seeder.name, "customized_users_table_backup_seeder");
    assert!(
        seeder
            .source
            .contains("pub async fn customized_users_table_backup_seeder()")
    );
    assert!(
        seeder
            .source
            .contains("db::table(\"users\").connection(\"reporting\").delete()")
    );
    assert!(
        seeder
            .source
            .contains("db::table(\"users\").connection(\"reporting\")\n        .insert([")
    );
    Ok(())
}

#[test]
fn every_option_is_written_and_the_output_matches_the_snapshot() -> laravel_seed_generator::Result<()> {
    let data = TableData::new("options", ["id", "payload"])
        .row([SeedValue::Int(1), SeedValue::Bytes(vec![0xde, 0xad])])
        .row([SeedValue::Int(2), SeedValue::Null(ValueKind::Bytes)]);
    let mut options = SeederOptions::default();
    options.skip_fk_checks = true;
    options.reset_sequences = true;
    options.prerun = Some("crate::SeedingStarted".into());
    options.postrun = Some("crate::SeedingFinished".into());
    options.blob_format = BlobFormat::Base64;
    support::assert_snapshot("options_table_seeder", &generate_seeder(&data, &options)?.source);

    let data = TableData::new("orders", ["id", "payload"])
        .row([SeedValue::Int(1), SeedValue::Bytes(b"a\"\\\x00\xff".to_vec())]);
    let mut options = SeederOptions::default();
    options.connection = Some("reporting".into());
    options.prefix = Some("Reporting".into());
    options.skip_fk_checks = true;
    options.reset_sequences = true;
    options.blob_format = BlobFormat::Escaped;
    let seeder = generate_seeder(&data, &options)?;
    assert_eq!(seeder.name, "reporting_orders_table_seeder");
    support::assert_snapshot("reporting_orders_table_seeder", &seeder.source);
    Ok(())
}

#[test]
fn a_custom_stub_replaces_the_template() -> laravel_seed_generator::Result<()> {
    let mut options = SeederOptions::default();
    options.stub = Some(
        "{{imports}}\n// {{class}} / {{function}} for {{table}}{{connection}}\npub async fn {{function}}() -> laravel::Result<()> {\n{{statements}}    Ok(())\n}\n"
            .into(),
    );
    let data = TableData::new("users", ["id"]).row([SeedValue::Int(1)]);
    let source = generate_seeder(&data, &options)?.source;
    assert!(source.starts_with(
        "use laravel::db::{self, seeder, values};\n// users_table_seeder / users_table_seeder for users\n"
    ));

    options.stub = Some("{{nonsense}}".into());
    assert!(matches!(generate_seeder(&data, &options), Err(Error::UnknownPlaceholder(name)) if name == "nonsense"));

    // Braces that are not placeholders pass through.
    options.stub = Some("fn f() { format!(\"{{x y}}\"); }".into());
    assert_eq!(
        generate_seeder(&data, &options)?.source,
        "fn f() { format!(\"{{x y}}\"); }"
    );
    Ok(())
}

#[test]
fn bad_input_is_rejected() {
    let data = TableData::new("users", ["id", "name"]).row([SeedValue::Int(1)]);
    assert!(matches!(
        generate_seeder(&data, &SeederOptions::default()),
        Err(Error::RowWidth {
            row: 0,
            found: 1,
            expected: 2,
            ..
        })
    ));

    let mut options = SeederOptions::default();
    options.prerun = Some("crate::events::Started); std::process::exit(1); (".into());
    assert!(matches!(
        generate_seeder(&TableData::new("users", ["id"]), &options),
        Err(Error::InvalidName { .. })
    ));

    options.prerun = None;
    options.reset_sequences = true;
    assert!(matches!(
        generate_seeder(&TableData::new("odd table", ["id"]), &options),
        Err(Error::InvalidName { .. })
    ));
}

#[test]
fn registration_helpers_compose() -> laravel_seed_generator::Result<()> {
    let registered = add_call(&add_module(NEW_MODULE, "users_table_seeder"), "users_table_seeder")?;
    assert!(registered.contains("mod users_table_seeder;"));
    assert!(registered.contains("pub use users_table_seeder::users_table_seeder;"));
    assert!(registered.contains("    // iseed_start\n    users_table_seeder().await?;\n    // iseed_end"));
    Ok(())
}
