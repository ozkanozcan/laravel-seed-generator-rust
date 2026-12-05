# laravel-seed-generator

> Part of **OzSuite**, open-source packages for Laravel Rust by Özkan Özcan. A community package, not an official Laravel package. See [all OzSuite packages](https://github.com/ozkanozcan/laravel-rust-packages).

Generate [Laravel Rust](https://laravel.com/rust) seeders from the rows that are already in your database. It is the
**Laravel Rust counterpart of [`orangehill/iseed`](https://github.com/orangehill/iseed)** (inverse seed generator), by
Tihomir Opacic and the Orange Hill Development contributors. The command is called `iseed`, takes the same options
and writes the same kind of file: delete the table, insert the rows in chunks.

> **Beta notice.** Laravel Rust (`laravel-rust` 0.1.x and 0.2.x) is in beta and its API may change before 1.0. All framework
> code in this crate lives in the `integration` module behind the `laravel` feature, so a framework change only
> touches that layer. The row-to-source generator does not depend on a database or on the framework.

## Installation

```shell
cargo add laravel-seed-generator
```

SQLite is the default backend. For PostgreSQL or MySQL:

```shell
cargo add laravel-seed-generator --no-default-features --features laravel,postgres   # or mysql
```

Use only the generator, without Laravel Rust or a database:

```shell
cargo add laravel-seed-generator --no-default-features
```

## Register the provider

Laravel Rust has no package auto-discovery. Add the provider in `src/app.rs`:

```rust
use laravel::Application;
use laravel_seed_generator::IseedServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(IseedServiceProvider);
})
```

The provider registers the `iseed` config section and the `iseed` command.

## Generate seeders

```shell
laravel iseed users                  # database/seeders/users_table_seeder.rs
laravel iseed users,posts            # one seeder per table
laravel iseed                        # one seeder for every table
laravel iseed users --max=10 --orderby=id --direction=desc --exclude=password
```

The generated file is a normal Laravel Rust seeder:

```rust
use laravel::db::{self, seeder, values};

/// Auto generated seed file for the `users` table.
#[seeder]
pub async fn users_table_seeder() -> laravel::Result<()> {
    db::table("users").delete().await?;

    db::table("users")
        .insert([
            values! {
                "id": 1,
                "email": "admin@example.com",
                "name": "Admin User",
                "bio": None::<String>,
                "active": true,
            },
        ])
        .await?;

    Ok(())
}
```

Seeders in `database/seeders` are discovered by `#[seeder]`; run them with `laravel db:seed users_table_seeder`, or
call them from your default seeder. Unless you pass `--noregister`, `iseed` does that for you: it creates
`database/seeders/mod.rs` when it is missing, adds `mod users_table_seeder;` and `pub use ...;`, and adds
`users_table_seeder().await?;` to the `#[seeder(default)]` function. Put the markers `// iseed_start` and
`// iseed_end` in that function to choose where the calls go, as with `#iseed_start` in iSeed; `--clean` empties that
section first.

### Options

| Option | Meaning |
| --- | --- |
| `[tables]` | Comma separated table names. Every table of the connection when omitted. |
| `--clean` | Empty the `// iseed_start` section of `database/seeders/mod.rs` first. |
| `--force` | Overwrite existing seeder files without asking. |
| `--database=NAME` | Read from this connection; the generated statements use it too (`.connection("NAME")`). |
| `--max=N` | Export at most N rows per table. |
| `--skip=N` | Skip N rows first; with `--max` and `--orderby` this pages through a big table. |
| `--chunksize=N` | Rows per `insert`. Wide tables get smaller chunks so one statement never binds more than 30,000 values. |
| `--exclude=a,b` | Columns to leave out. |
| `--orderby=COL`, `--direction=asc\|desc` | Sort the rows. `COL` must be a column of the table. |
| `--where="SQL"` | A condition added to the query as written. It is not a bound parameter, so only pass text you trust. |
| `--classnameprefix=P`, `--classnamesuffix=S` | `users` becomes `users_table_seeder`; with `P` and `S` it is `p_users_table_s_seeder`. |
| `--prerun=PATH`, `--postrun=PATH` | Dispatch an event before or after the inserts. `PATH` is a unit struct deriving `Event`, such as `crate::events::SeedingStarted`. A comma separated list lines up with the tables, `--prerun=,crate::events::B` skips the first. A failing listener stops the seeder. |
| `--skip-fk-checks` | Run the statements inside the framework's `without_foreign_key_constraints`. |
| `--reset-sequences` | After inserting, move the PostgreSQL sequence of `id` past the largest id (only runs on PostgreSQL). |
| `--noregister` | Write the file but do not touch `mod.rs`. |
| `--blob-format=hex\|base64\|escaped` | How binary columns are written. Defaults to `ISEED_BLOB_FORMAT`. |

`--noindex` and `--dumpauto` are accepted and ignored: a Rust seeder lists its rows without indexes anyway, and
seeders are found at compile time, so there is no autoloader to dump.

### What is written

Values keep their type, so the seeder behaves the same on every backend:

- Text is a string literal. Quotes, backslashes, control characters and invisible or bidirectional Unicode marks are
  escaped; all other Unicode stays readable.
- `NULL` is typed (`None::<i64>`, `None::<String>`, ...) so PostgreSQL binds the right type.
- Booleans, integers (also beyond `i64`), floats (shortest text that reads back as the same number, `NaN` and the
  infinities included).
- Binary data: hex (default), base64 or a byte-string literal. The first two add a small helper function to the file.
- On PostgreSQL and MySQL, decimals, dates, times, timestamps, UUIDs and JSON are parsed into their typed values at run
  time (`"2024-02-29".parse::<laravel::time::civil::Date>()?`). On SQLite, which stores them as text, the stored text
  is kept byte for byte. JSON columns need `serde_json` in your application.

## Configuration

Settings are read from the environment. Put them in `.env`:

| Variable | Default | Meaning |
| --- | --- | --- |
| `ISEED_PATH` | `database/seeders` | Where seeders are written, relative to the base path (`path` in iSeed). |
| `ISEED_CHUNK_SIZE` | `500` | Most rows in one `insert` (`chunk_size` in iSeed). |
| `ISEED_STUB_PATH` | none | Directory with your own `seed.stub` (`stub_path` in iSeed). |
| `ISEED_BLOB_FORMAT` | `hex` | `hex`, `base64` or `escaped`. |

To change one field in code, use `config.section_mut::<IseedConfig>()` in `with_config`.

### Custom stub

Put a `seed.stub` in the directory named by `ISEED_STUB_PATH`. It may use these placeholders, which each carry their own
indentation and line breaks: `{{imports}}`, `{{function}}` (also `{{class}}`), `{{table}}`, `{{connection}}`
(empty or `.connection("name")`), `{{statements}}` (delete and inserts, with the foreign key and sequence options
applied), `{{insert_statements}}`, `{{prerun_event}}`, `{{postrun_event}}` and `{{helpers}}`. An unknown placeholder is
an error. The built-in template is `laravel_seed_generator::DEFAULT_STUB`.

## Use it from code

```rust
use laravel_seed_generator::{ReadOptions, SeederOptions, generate_table};

let mut read = ReadOptions::default();
read.order_by = Some("id".into());
let seeder = generate_table("users", &read, &SeederOptions::default()).await?;

std::fs::write(format!("database/seeders/{}.rs", seeder.name), seeder.source)?;
```

Without a database, build the rows yourself:

```rust
use laravel_seed_generator::{SeedValue, SeederOptions, TableData, generate_seeder};

let data = TableData::new("users", ["id", "name"])
    .row([SeedValue::Int(1), SeedValue::Text("Ada".into())]);
let seeder = generate_seeder(&data, &SeederOptions::default())?;
```

`laravel_seed_generator::register` holds the text edits that add a seeder to `mod.rs`, so you can reuse them in your own tools.

## Differences from iSeed

- The seeder is a Rust function named `users_table_seeder` in `users_table_seeder.rs`, not a class.
- `--prerun` and `--postrun` take the path of an event type, not an event name, because Laravel Rust events are types.
- `--skip-fk-checks` uses the framework's `without_foreign_key_constraints`, so it works on SQLite, PostgreSQL and
  MySQL, not only MySQL.
- `--noindex` and `--dumpauto` have no effect (see above). `--blob-format` is new.

## Feature flags

| Feature | Default | Meaning |
| --- | --- | --- |
| `laravel` | yes | The command, config section, provider and database reader. Needs a backend feature. |
| `sqlite` | yes | SQLite backend. |
| `postgres` | no | PostgreSQL backend. |
| `mysql` | no | MySQL backend. |

## Testing

```shell
cargo test
cargo test --no-default-features
```

The tests never use an external service. The snapshot files in `tests/snapshots` are compiled as modules of the test
crates, so generated code is known to build; the SQLite tests seed a table from its own generated seeder and read it
back unchanged. Run `UPDATE_SNAPSHOTS=1 cargo test` after a deliberate change of the output.

## Credits and license

Counterpart of [orangehill/iseed](https://github.com/orangehill/iseed) (BSD-2-Clause, Copyright (c) 2013 Orange Hill
Development); its notice is kept in [NOTICE](NOTICE). The code of this crate is written from scratch.

## OzSuite packages

OzSuite is a family of open-source packages for Laravel Rust, maintained by Özkan Özcan. The full, up-to-date list lives at [ozkanozcan/laravel-rust-packages](https://github.com/ozkanozcan/laravel-rust-packages).

## Support and custom work

This package is built and maintained by [Özkan Özcan](https://ozkanozcan.com). See it running in the
[live demo](https://rustdemo.ozkanozcan.com).

Need a fix sooner, a custom feature, a port of another Laravel package, or a project moved to Laravel Rust?
[Hire me](https://ozkanozcan.com/laravel-rust/?utm_source=github&utm_medium=readme&utm_campaign=laravel-seed-generator-rust): I reply within one working day.

## License

MIT. See [LICENSE](LICENSE).
