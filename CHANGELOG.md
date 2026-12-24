# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org/) (0.x releases may change the API between minor versions).

## [0.2.2] - 2026-12-25

### Changed

- Accept Laravel Rust 0.5 as well as 0.3 to 0.4 (`laravel-rust = ">=0.3, <0.6"`). No code changes; the package builds
  and its tests pass on 0.5.

## [0.2.1] - 2026-12-18

### Changed

- The `laravel` feature now accepts Laravel Rust 0.4 as well as 0.3 (`laravel-rust = ">=0.3, <0.5"`). No
  code changes; the package builds and its tests pass on 0.4.

## [0.2.0] - 2026-12-09

### Changed

- Requires Laravel Rust 0.3 (`laravel-rust = "0.3"`), which replaced sqlx with its own database drivers. The
  integration uses the renamed `laravel::db` types (`Transaction`, `Connection`, `Row`). Applications on Laravel
  Rust 0.2 or older stay on the previous release of this package.
- The table reader no longer goes through sqlx row types. On PostgreSQL and MySQL or MariaDB a cell is read by its
  column's declared type; on SQLite by the stored value, as before. MariaDB `json` columns (`longtext` with a
  `json_valid` check) are read as JSON. A column of a type the reader does not map is read as text.
- The reader works with every database backend enabled on `laravel-rust`; the "backend not enabled" error is gone.
- New `tests/servers.rs` checks every mapped type against real PostgreSQL and MariaDB servers when
  `SEED_TEST_POSTGRES_URL` and `SEED_TEST_MARIADB_URL` are set.

## [0.1.1] - 2026-12-05

### Changed

- The `laravel` feature now accepts Laravel Rust 0.2 as well as 0.1 (`laravel-rust = ">=0.1, <0.3"`). No code
  changes; the package builds and its tests pass on both lines.

## [0.1.0] - 2026-12-03

First release, a Rust counterpart of the PHP package `orangehill/iseed`.

### Added

- Core, framework-independent: `generate_seeder` turns a `TableData` (columns and `SeedValue` rows) into the source of
  a Laravel Rust `#[seeder]` function. Strings are escaped (quotes, backslashes, control characters, bidirectional
  and zero-width marks; other Unicode is kept), `NULL` is typed (`None::<i64>`), booleans, integers (including values
  beyond `i64`), floats (shortest exact text, `NaN` and infinities), decimals, dates, times, timestamps, UUIDs and
  JSON are written as typed values, and binary data is written as hex (default), base64 or a byte-string literal.
- Seeder naming like iSeed (`users` becomes `users_table_seeder`, with `--classnameprefix` and `--classnamesuffix`),
  chunked inserts (`chunk_size`, lowered automatically for wide tables), a custom stub template with placeholders,
  `prerun` and `postrun` events, foreign key checks skipped through the framework's
  `without_foreign_key_constraints`, PostgreSQL sequence reset, and a named connection.
- `register` module: adds `mod` and `pub use` lines and the `name().await?` call to `database/seeders/mod.rs` (inside
  an `// iseed_start` and `// iseed_end` section when there is one), and cleans the section (`--clean`).
- `laravel` feature (default) with backend features `sqlite` (default), `postgres` and `mysql`: the `iseed` command with
  the options of `php artisan iseed` (`tables`, `--clean`, `--force`, `--database`, `--max`, `--chunksize`,
  `--exclude`, `--prerun`, `--postrun`, `--noregister`, `--orderby`, `--direction`, `--classnameprefix`,
  `--classnamesuffix`, `--where`, `--skip-fk-checks`, `--skip`, `--reset-sequences`, plus `--blob-format`), the `iseed`
  config section (`ISEED_PATH`, `ISEED_CHUNK_SIZE`, `ISEED_STUB_PATH`, `ISEED_BLOB_FORMAT`), `IseedServiceProvider`,
  and `read_table`, `list_tables` and `generate_table` to use the reader from code.
- Tests: snapshot tests whose snapshot files are compiled as modules, so generated code is known to build, and a
  round trip on the framework's in-memory SQLite that seeds a table from its own generated seeder and reads it back
  unchanged (strings, NULLs, booleans, numbers, blobs, dates, unicode).
