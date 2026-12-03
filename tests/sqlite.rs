//! The integration against the framework's in-memory SQLite: read real tables, write seeders, compile them (the
//! snapshot files are modules of this crate) and run them to check that the rows come back unchanged.
#![cfg(all(feature = "laravel", feature = "sqlite"))]

mod support;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use laravel::Application;
use laravel::config::database::ConnectionConfig;
use laravel::db;
use laravel::foundation::ApplicationBuilder;
use laravel::testing::MakesConsoleRequests as _;
use laravel_seed_generator::{
    BlobFormat, Error, IseedServiceProvider, ReadOptions, SeedValue, SeederOptions, SortDirection, ValueKind,
    generate_table, list_tables, read_table,
};

// Each snapshot is generated from a table below. They are compiled here and run by the tests.
#[rustfmt::skip]
#[path = "snapshots/items_table_seeder.rs"]
mod items_table_seeder;
#[rustfmt::skip]
#[path = "snapshots/blobs_table_hex_seeder.rs"]
mod blobs_table_hex_seeder;
#[rustfmt::skip]
#[path = "snapshots/blobs_table_base64_seeder.rs"]
mod blobs_table_base64_seeder;
#[rustfmt::skip]
#[path = "snapshots/blobs_table_escaped_seeder.rs"]
mod blobs_table_escaped_seeder;
#[rustfmt::skip]
#[path = "snapshots/parents_table_fk_seeder.rs"]
mod parents_table_fk_seeder;

/// A scratch directory that is the application's base path.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "laravel-seed-generator-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&path).expect("the scratch directory should be creatable");
        Self(path)
    }

    fn read(&self, relative: &str) -> String {
        std::fs::read_to_string(self.0.join(relative)).unwrap_or_else(|error| panic!("{relative}: {error}"))
    }

    fn exists(&self, relative: &str) -> bool {
        self.0.join(relative).exists()
    }

    fn write(&self, relative: &str, contents: &str) {
        let path = self.0.join(relative);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("the directory should be creatable");
        std::fs::write(path, contents).expect("the file should be writable");
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl std::ops::Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

fn configure(base: &Path) -> ApplicationBuilder {
    Application::configure()
        .for_testing(base)
        .with_providers(|providers| {
            providers.add(IseedServiceProvider);
        })
        .with_services(|app| {
            app.discover(env!("CARGO_CRATE_NAME"));
        })
        .with_seeders(|seeders, _| {
            seeders.discover(env!("CARGO_CRATE_NAME"));
        })
        .with_config(|config, _| {
            // One connection, so every query sees the same in-memory database.
            let mut memory = ConnectionConfig::new("sqlite::memory:");
            memory.max_connections = 1;
            config.database.default = "primary".into();
            config.database.connections.insert("primary".into(), memory);
        })
}

async fn run(sql: &'static str) -> laravel::Result<()> {
    db::default_connection()?.query(sql).statement().await?;
    Ok(())
}

async fn create_items() -> laravel::Result<()> {
    run("CREATE TABLE items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            note TEXT,
            active BOOLEAN,
            qty INTEGER,
            price REAL,
            balance DECIMAL(10, 2),
            payload BLOB,
            created_at DATETIME,
            birthday DATE,
            code TEXT
        )")
    .await?;

    let tricky = "He said \"hi\"\\ path\nnew line\ttab 'single' {{table}} #[seeder] \u{0} \u{7} \r\n end";
    let unicode = "Özkan Özcan çğışÖÜ 日本語 😀 e\u{301} \u{200d} \u{2028}";
    let blob = vec![0_u8, 1, 2, 253, 254, 255];
    type Row<'a> = (
        &'a str,
        Option<&'a str>,
        Option<bool>,
        Option<i64>,
        Option<f64>,
        Option<&'a str>,
        Option<Vec<u8>>,
        Option<&'a str>,
        Option<&'a str>,
        Option<&'a str>,
    );
    let rows: [Row<'_>; 5] = [
        (
            "plain",
            None,
            Some(true),
            Some(42),
            Some(3.5),
            Some("19.99"),
            Some(blob),
            Some("2024-02-29 15:30:00"),
            Some("2024-02-29"),
            Some("007"),
        ),
        (
            tricky,
            Some("a note"),
            Some(false),
            Some(-1),
            Some(0.1),
            Some("0.10"),
            Some(Vec::new()),
            Some("2024-02-29T15:30:00.123456Z"),
            None,
            Some(""),
        ),
        (
            unicode,
            Some(""),
            None,
            Some(i64::MAX),
            Some(1e300),
            None,
            None,
            None,
            None,
            None,
        ),
        (
            "big",
            None,
            Some(true),
            Some(i64::MIN),
            Some(-2.5e-7),
            None,
            None,
            None,
            None,
            Some("5"),
        ),
        (
            "whole",
            None,
            Some(false),
            None,
            Some(3.0),
            None,
            None,
            None,
            None,
            None,
        ),
    ];
    for (name, note, active, qty, price, balance, payload, created_at, birthday, code) in rows {
        db::query!(
            "INSERT INTO items (name, note, active, qty, price, balance, payload, created_at, birthday, code)
             VALUES ({name}, {note}, {active}, {qty}, {price}, {balance}, {payload}, {created_at}, {birthday}, {code})"
        )
        .insert()
        .await?;
    }

    Ok(())
}

#[tokio::test]
async fn a_table_round_trips_through_its_seeder() -> laravel::Result<()> {
    let base = Scratch::new();
    let app = configure(&base).create();

    app.scope(async || {
        create_items().await?;

        let before = read_table("items", &ReadOptions::default()).await?;
        assert_eq!(before.rows.len(), 5);
        assert_eq!(before.columns[0], "id");
        // Types come from the stored values and the declared column types.
        assert_eq!(before.rows[0][3], SeedValue::Bool(true));
        assert_eq!(before.rows[0][2], SeedValue::Null(ValueKind::Text));
        assert_eq!(before.rows[0][7], SeedValue::Bytes(vec![0, 1, 2, 253, 254, 255]));
        assert_eq!(before.rows[0][5], SeedValue::Float(3.5));
        assert_eq!(before.rows[2][4], SeedValue::Int(i64::MAX));
        assert_eq!(before.rows[2][3], SeedValue::Null(ValueKind::Bool));
        assert_eq!(before.rows[4][5], SeedValue::Float(3.0), "a whole float stays a float");
        assert_eq!(
            before.rows[0][10],
            SeedValue::Text("007".into()),
            "text that looks like a number stays text"
        );

        let seeder = generate_table("items", &ReadOptions::default(), &SeederOptions::default()).await?;
        assert_eq!(seeder.name, "items_table_seeder");
        support::assert_snapshot("items_table_seeder", &seeder.source);

        db::table("items").delete().await?;
        app.command("db:seed items_table_seeder").await.assert_successful();

        let after = read_table("items", &ReadOptions::default()).await?;
        assert_eq!(after, before, "the seeded rows read back exactly as they were");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn blobs_round_trip_in_every_format() -> laravel::Result<()> {
    let base = Scratch::new();
    let app = configure(&base).create();

    app.scope(async || {
        run("CREATE TABLE blobs (id INTEGER PRIMARY KEY, data BLOB)").await?;
        let every_byte: Vec<u8> = (0..=255).collect();
        for (id, data) in [
            (1_i64, Some(every_byte)),
            (2, Some(Vec::new())),
            (3, None),
            (4, Some(vec![0])),
            (5, Some(b"\"quote\\ \xe2\x82".to_vec())),
            (6, Some(vec![0xfb, 0xff])),
        ] {
            db::query!("INSERT INTO blobs (id, data) VALUES ({id}, {data})")
                .insert()
                .await?;
        }
        let before = read_table("blobs", &ReadOptions::default()).await?;

        for (format, suffix) in [
            (BlobFormat::Hex, "hex"),
            (BlobFormat::Base64, "base64"),
            (BlobFormat::Escaped, "escaped"),
        ] {
            let mut options = SeederOptions::default();
            options.blob_format = format;
            options.suffix = Some(suffix.into());
            let seeder = generate_table("blobs", &ReadOptions::default(), &options).await?;
            support::assert_snapshot(&seeder.name, &seeder.source);

            db::table("blobs").delete().await?;
            app.command(&format!("db:seed {}", seeder.name))
                .await
                .assert_successful();
            assert_eq!(read_table("blobs", &ReadOptions::default()).await?, before, "{suffix}");
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn foreign_key_checks_can_be_skipped() -> laravel::Result<()> {
    let base = Scratch::new();
    let app = configure(&base).create();

    app.scope(async || {
        run("CREATE TABLE parents (id INTEGER PRIMARY KEY, name TEXT NOT NULL)").await?;
        run("CREATE TABLE children (id INTEGER PRIMARY KEY, parent_id INTEGER NOT NULL REFERENCES parents (id))")
            .await?;
        run("INSERT INTO parents (id, name) VALUES (1, 'a'), (2, 'b')").await?;
        run("INSERT INTO children (id, parent_id) VALUES (10, 1)").await?;

        assert!(
            db::table("parents").delete().await.is_err(),
            "without the option the delete would break the child's reference"
        );

        // The rows are replaced under the child, so the references only hold again once the seeder is done.
        let mut options = SeederOptions::default();
        options.skip_fk_checks = true;
        options.suffix = Some("fk".into());
        let seeder = generate_table("parents", &ReadOptions::default(), &options).await?;
        support::assert_snapshot(&seeder.name, &seeder.source);
        app.command(&format!("db:seed {}", seeder.name))
            .await
            .assert_successful();

        assert_eq!(db::table("parents").count().await?, 2);
        assert_eq!(db::table("children").count().await?, 1);
        Ok(())
    })
    .await
}

async fn create_people() -> laravel::Result<()> {
    run("CREATE TABLE people (id INTEGER PRIMARY KEY, name TEXT NOT NULL, age INTEGER, email TEXT)").await?;
    run("CREATE TABLE places (id INTEGER PRIMARY KEY, label TEXT)").await?;
    run("INSERT INTO places (id, label) VALUES (1, 'x')").await?;
    for (id, name, age) in [
        (1, "Ada", 36),
        (2, "Brian", 45),
        (3, "Carla", 29),
        (4, "Dev", 52),
        (5, "Eve", 31),
        (6, "Finn", 40),
    ] {
        let email = format!("{}@example.com", name.to_lowercase());
        db::query!("INSERT INTO people (id, name, age, email) VALUES ({id}, {name}, {age}, {email})")
            .insert()
            .await?;
    }
    Ok(())
}

fn names(data: &laravel_seed_generator::TableData) -> Vec<String> {
    let at = data
        .columns
        .iter()
        .position(|column| column == "name")
        .expect("a name column");
    data.rows
        .iter()
        .map(|row| match &row[at] {
            SeedValue::Text(name) => name.clone(),
            other => panic!("{other:?}"),
        })
        .collect()
}

#[tokio::test]
async fn read_options_limit_order_and_filter_rows() -> laravel::Result<()> {
    let base = Scratch::new();
    let app = configure(&base).create();

    app.scope(async || {
        create_people().await?;
        let read = async |options: ReadOptions| read_table("people", &options).await;

        let mut options = ReadOptions::default();
        options.max = Some(2);
        options.order_by = Some("age".into());
        assert_eq!(names(&read(options.clone()).await?), ["Carla", "Eve"]);

        options.direction = SortDirection::Desc;
        assert_eq!(names(&read(options.clone()).await?), ["Dev", "Brian"]);

        options.skip = Some(2);
        assert_eq!(
            names(&read(options.clone()).await?),
            ["Finn", "Ada"],
            "skip pages through the sorted rows"
        );

        let mut options = ReadOptions::default();
        options.skip = Some(4);
        assert_eq!(read(options).await?.rows.len(), 2, "skip works without max");

        let mut options = ReadOptions::default();
        options.where_clause = Some("age > 35 AND name <> 'Dev'".into());
        options.order_by = Some("id".into());
        assert_eq!(names(&read(options).await?), ["Ada", "Brian", "Finn"]);

        let mut options = ReadOptions::default();
        options.exclude = vec!["id".into(), "email".into(), "nope".into()];
        let data = read(options).await?;
        assert_eq!(data.columns, ["name", "age"]);
        assert!(data.rows.iter().all(|row| row.len() == 2));
        Ok(())
    })
    .await
}

#[tokio::test]
async fn bad_requests_are_errors() -> laravel::Result<()> {
    let base = Scratch::new();
    let app = configure(&base).create();

    app.scope(async || {
        create_people().await?;

        assert!(matches!(
            read_table("missing", &ReadOptions::default()).await,
            Err(Error::TableNotFound(table)) if table == "missing"
        ));

        let mut options = ReadOptions::default();
        options.order_by = Some("age; DROP TABLE people".into());
        assert!(matches!(
            read_table("people", &options).await,
            Err(Error::InvalidName { .. })
        ));

        let mut options = ReadOptions::default();
        options.exclude = ["id", "name", "age", "email"].map(String::from).to_vec();
        assert!(matches!(
            read_table("people", &options).await,
            Err(Error::InvalidName { .. })
        ));

        let mut options = ReadOptions::default();
        options.connection = Some("nowhere".into());
        assert!(matches!(read_table("people", &options).await, Err(Error::Database(_))));

        assert_eq!(db::table("people").count().await?, 6, "nothing was dropped");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn all_tables_are_listed() -> laravel::Result<()> {
    let base = Scratch::new();
    let app = configure(&base).create();

    app.scope(async || {
        create_people().await?;
        let tables = list_tables(None).await?;
        assert!(
            tables.contains(&"people".to_owned()) && tables.contains(&"places".to_owned()),
            "{tables:?}"
        );
        assert!(tables.iter().all(|table| !table.starts_with("sqlite_")));
        assert_eq!(list_tables(Some("primary")).await?, tables);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn the_command_writes_and_registers_a_seeder() -> laravel::Result<()> {
    let base = Scratch::new();
    let app = configure(&base).create();

    app.scope(async || {
        create_people().await?;

        app.command("iseed people")
            .await
            .assert_successful()
            .assert_error_output_contains("Created a seed file from table people");

        let seeder = base.read("database/seeders/people_table_seeder.rs");
        assert!(seeder.contains("pub async fn people_table_seeder() -> laravel::Result<()> {"));
        assert!(seeder.contains("\"name\": \"Ada\","));

        let module = base.read("database/seeders/mod.rs");
        assert!(module.contains("mod people_table_seeder;"), "{module}");
        assert!(
            module.contains("pub use people_table_seeder::people_table_seeder;"),
            "{module}"
        );
        assert!(
            module.contains("    // iseed_start\n    people_table_seeder().await?;\n    // iseed_end"),
            "{module}"
        );

        // A second table lands in the same section, and registering twice changes nothing.
        app.command("iseed places").await.assert_successful();
        app.command("iseed people --force").await.assert_successful();
        let module = base.read("database/seeders/mod.rs");
        assert_eq!(module.matches("people_table_seeder().await?;").count(), 1, "{module}");
        assert!(module.find("people_table_seeder().await?;") < module.find("places_table_seeder().await?;"));
        assert_eq!(module.matches("mod people_table_seeder;").count(), 1);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn existing_seeders_need_confirmation_or_force() -> laravel::Result<()> {
    let base = Scratch::new();
    let app = configure(&base).create();

    app.scope(async || {
        create_people().await?;
        app.command("iseed people --noregister").await.assert_successful();
        assert!(
            !base.exists("database/seeders/mod.rs"),
            "--noregister leaves the module alone"
        );

        base.write("database/seeders/people_table_seeder.rs", "// edited by hand\n");
        app.command("iseed people")
            .expects_confirmation(
                "File people_table_seeder.rs already exists. Do you wish to override it?",
                false,
            )
            .await
            .assert_successful();
        assert_eq!(
            base.read("database/seeders/people_table_seeder.rs"),
            "// edited by hand\n"
        );

        app.command("iseed people")
            .expects_confirmation(
                "File people_table_seeder.rs already exists. Do you wish to override it?",
                true,
            )
            .await
            .assert_successful();
        assert!(
            base.read("database/seeders/people_table_seeder.rs")
                .contains("\"name\": \"Ada\"")
        );

        base.write("database/seeders/people_table_seeder.rs", "// edited by hand\n");
        app.command("iseed people --force --noregister")
            .await
            .assert_successful();
        assert!(
            base.read("database/seeders/people_table_seeder.rs")
                .contains("\"name\": \"Ada\"")
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn command_options_shape_the_output() -> laravel::Result<()> {
    let base = Scratch::new();
    let app = configure(&base).create();

    app.scope(async || {
        create_people().await?;

        app.command(
            "iseed people --max=2 --orderby=age --direction=desc --exclude=id,email --classnameprefix=Customized \
             --classnamesuffix=Backup --chunksize=1 --noregister --noindex --dumpauto=false",
        )
        .await
        .assert_successful();
        let seeder = base.read("database/seeders/customized_people_table_backup_seeder.rs");
        assert!(seeder.contains("pub async fn customized_people_table_backup_seeder()"));
        assert_eq!(seeder.matches(".insert([").count(), 2, "two rows, one per chunk:\n{seeder}");
        assert!(seeder.find("\"Dev\"") < seeder.find("\"Brian\""));
        assert!(!seeder.contains("\"email\"") && !seeder.contains("\"id\""));

        app.command("iseed people --where=\"age > 50\" --classnameprefix=Where --noregister")
            .await
            .assert_successful();
        let seeder = base.read("database/seeders/where_people_table_seeder.rs");
        assert!(seeder.contains("\"Dev\"") && !seeder.contains("\"Ada\""));

        app.command("iseed people --prerun=crate::events::Started --postrun=crate::events::Done --classnameprefix=Events --noregister --skip-fk-checks --reset-sequences")
            .await
            .assert_successful();
        let seeder = base.read("database/seeders/events_people_table_seeder.rs");
        assert!(seeder.contains("laravel::event::dispatch(crate::events::Started).await?;"));
        assert!(seeder.contains("laravel::event::dispatch(crate::events::Done).await?;"));
        assert!(seeder.contains("without_foreign_key_constraints"));
        assert!(seeder.contains("setval(pg_get_serial_sequence('people', 'id')"));
        Ok(())
    })
    .await
}

#[tokio::test]
async fn without_tables_every_table_gets_a_seeder() -> laravel::Result<()> {
    let base = Scratch::new();
    let app = configure(&base).create();

    app.scope(async || {
        create_people().await?;
        app.command("iseed").await.assert_successful();

        assert!(base.exists("database/seeders/people_table_seeder.rs"));
        assert!(base.exists("database/seeders/places_table_seeder.rs"));
        let module = base.read("database/seeders/mod.rs");
        assert!(module.contains("people_table_seeder().await?;") && module.contains("places_table_seeder().await?;"));
        Ok(())
    })
    .await
}

#[tokio::test]
async fn an_unknown_table_fails_the_command() -> laravel::Result<()> {
    let base = Scratch::new();
    let app = configure(&base).create();

    app.scope(async || {
        create_people().await?;
        app.command("iseed missing")
            .await
            .assert_failed()
            .assert_error_output_contains("table `missing` was not found");
        assert!(!base.exists("database/seeders"));

        app.command("iseed people --direction=sideways")
            .await
            .assert_failed()
            .assert_error_output_contains("a direction is `asc` or `desc`");
        app.command("iseed people --orderby=nope")
            .await
            .assert_failed()
            .assert_error_output_contains("it is not a column of the table");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn clean_empties_the_section_before_registering() -> laravel::Result<()> {
    let base = Scratch::new();
    let app = configure(&base).create();

    app.scope(async || {
        create_people().await?;
        app.command("iseed people").await.assert_successful();
        app.command("iseed places --clean").await.assert_successful();

        let module = base.read("database/seeders/mod.rs");
        assert!(!module.contains("people_table_seeder().await?;"), "{module}");
        assert!(module.contains("places_table_seeder().await?;"), "{module}");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn the_config_section_moves_the_output_and_sets_the_chunk_size() -> laravel::Result<()> {
    let base = Scratch::new();
    base.write("resources/stubs/seed.stub", "// custom {{function}} for {{table}}\n{{imports}}\n#[seeder]\npub async fn {{function}}() -> laravel::Result<()> {\n{{statements}}    Ok(())\n}\n");
    let app = configure(&base)
        .with_envs([
            ("ISEED_PATH", "src/seeders"),
            ("ISEED_CHUNK_SIZE", "3"),
            ("ISEED_STUB_PATH", "resources/stubs"),
            ("ISEED_BLOB_FORMAT", "escaped"),
        ])
        .create();

    app.scope(async || {
        create_people().await?;
        app.command("iseed people --noregister").await.assert_successful();

        let seeder = base.read("src/seeders/people_table_seeder.rs");
        assert!(
            seeder.starts_with("// custom people_table_seeder for people\n"),
            "{seeder}"
        );
        assert_eq!(seeder.matches(".insert([").count(), 2, "six rows in chunks of three");
        assert!(!base.exists("database/seeders"));

        let section = laravel::config()
            .section::<laravel_seed_generator::IseedConfig>()
            .clone();
        assert_eq!(section.chunk(), 3);
        assert_eq!(section.blob(), BlobFormat::Escaped);

        // A missing stub is reported, not ignored.
        std::fs::remove_file(base.join("resources/stubs/seed.stub")).expect("the stub exists");
        app.command("iseed people --noregister")
            .await
            .assert_failed()
            .assert_error_output_contains("could not read the stub");
        Ok(())
    })
    .await
}
