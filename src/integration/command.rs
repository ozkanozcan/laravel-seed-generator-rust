use std::path::{Path, PathBuf};

use ::laravel::config::Section;
use ::laravel::console::{Console, clap};

use super::config::IseedConfig;
use super::reader::{ReadOptions, SortDirection, generate_table, list_tables};
use crate::error::{Error, Result};
use crate::generator::SeederOptions;
use crate::register::{NEW_MODULE, add_call, add_module, clean_section};
use crate::render::BlobFormat;
use crate::seeder_name;

/// Generate seed files from existing tables.
///
/// With no table names, every table of the connection gets a seeder, like `php artisan iseed`.
#[derive(clap::Parser)]
#[command(name = "iseed")]
#[allow(clippy::struct_excessive_bools)]
pub struct Iseed {
    /// Comma separated table names; all tables when omitted.
    tables: Option<String>,
    /// Clean the iseed section of the seeders module before registering new seeders.
    #[arg(long)]
    clean: bool,
    /// Overwrite existing seeders without asking.
    #[arg(long)]
    force: bool,
    /// The database connection to read from.
    #[arg(long, value_name = "CONNECTION")]
    database: Option<String>,
    /// The most rows to export per table.
    #[arg(long, value_name = "ROWS")]
    max: Option<u64>,
    /// Rows per insert statement.
    #[arg(long, value_name = "ROWS")]
    chunksize: Option<usize>,
    /// Comma separated columns to leave out.
    #[arg(long, value_name = "COLUMNS")]
    exclude: Option<String>,
    /// Comma separated event paths to dispatch before seeding each table, such as `crate::events::Starting`.
    #[arg(long, value_name = "EVENTS")]
    prerun: Option<String>,
    /// Comma separated event paths to dispatch after seeding each table.
    #[arg(long, value_name = "EVENTS")]
    postrun: Option<String>,
    /// Accepted for compatibility with iSeed; rows are always written as a plain list.
    #[arg(long, hide = true)]
    noindex: bool,
    /// Accepted for compatibility with iSeed; Rust seeders are found at compile time, so there is nothing to dump.
    #[arg(long, hide = true, num_args = 0..=1, default_missing_value = "true", value_name = "BOOL")]
    dumpauto: Option<String>,
    /// Write the seeder file without adding it to the seeders module.
    #[arg(long)]
    noregister: bool,
    /// The column to sort rows by.
    #[arg(long, value_name = "COLUMN")]
    orderby: Option<String>,
    /// The sort direction: asc or desc.
    #[arg(long, value_name = "DIRECTION")]
    direction: Option<String>,
    /// Text put before the table in the seeder's name.
    #[arg(long, value_name = "PREFIX")]
    classnameprefix: Option<String>,
    /// Text put after the table in the seeder's name.
    #[arg(long, value_name = "SUFFIX")]
    classnamesuffix: Option<String>,
    /// A SQL condition that limits the exported rows, added to the query as written.
    #[arg(long = "where", value_name = "CONDITION")]
    where_clause: Option<String>,
    /// Run the seeder with foreign key checks off.
    #[arg(long = "skip-fk-checks")]
    skip_fk_checks: bool,
    /// Rows to skip before exporting.
    #[arg(long, value_name = "ROWS")]
    skip: Option<u64>,
    /// Reset the PostgreSQL sequence of the `id` column after seeding.
    #[arg(long = "reset-sequences")]
    reset_sequences: bool,
    /// How binary columns are written: hex, base64 or escaped. Defaults to `ISEED_BLOB_FORMAT`.
    #[arg(long = "blob-format", value_name = "FORMAT")]
    blob_format: Option<String>,
}

/// A comma separated list; `a,,b` keeps the empty slot so `--prerun` values stay aligned with the tables.
fn split(value: Option<&str>) -> Vec<String> {
    value
        .map(|value| value.split(',').map(|part| part.trim().to_owned()).collect())
        .unwrap_or_default()
}

fn nth(values: &[String], index: usize) -> Option<String> {
    values.get(index).filter(|value| !value.is_empty()).cloned()
}

fn io_error(action: &'static str, path: &Path, source: std::io::Error) -> Error {
    Error::Io {
        action,
        path: path.to_owned(),
        source,
    }
}

fn read_stub(config: &IseedConfig, base: &Path) -> Result<Option<String>> {
    let Some(directory) = config.stub_path.as_deref().filter(|path| !path.is_empty()) else {
        return Ok(None);
    };
    let file = base.join(directory).join("seed.stub");

    std::fs::read_to_string(&file)
        .map(Some)
        .map_err(|source| io_error("could not read the stub", &file, source))
}

fn write(path: &Path, contents: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| io_error("could not create", parent, source))?;
    }

    std::fs::write(path, contents).map_err(|source| io_error("could not write", path, source))
}

/// Add the seeder to `mod.rs`, creating the file when the application has no seeders module yet.
fn register(directory: &Path, name: &str) -> Result<()> {
    let file = directory.join("mod.rs");
    let current = match std::fs::read_to_string(&file) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => NEW_MODULE.to_owned(),
        Err(source) => return Err(io_error("could not read", &file, source)),
    };

    write(&file, &add_call(&add_module(&current, name), name)?)
}

fn clean(directory: &Path) -> Result<()> {
    let file = directory.join("mod.rs");
    match std::fs::read_to_string(&file) {
        Ok(contents) => write(&file, &clean_section(&contents)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(io_error("could not read", &file, source)),
    }
}

#[::laravel::console::command]
impl Iseed {
    async fn handle(self, console: &mut Console, config: Section<IseedConfig>) -> ::laravel::Result<u8> {
        match self.run(console, &config).await {
            Ok(code) => Ok(code),
            Err(error) => {
                console.error(error.to_string());

                Ok(1)
            }
        }
    }
}

impl Iseed {
    async fn run(&self, console: &mut Console, config: &IseedConfig) -> Result<u8> {
        let base: PathBuf = ::laravel::config().app.base_path.clone();
        let directory = base.join(&config.path);
        let direction: SortDirection = self.direction.as_deref().unwrap_or_default().parse()?;
        let blob_format = match self.blob_format.as_deref() {
            Some(value) => BlobFormat::parse(value).ok_or_else(|| Error::InvalidName {
                name: value.to_owned(),
                reason: "a blob format is `hex`, `base64` or `escaped`",
            })?,
            None => config.blob(),
        };

        let mut tables: Vec<String> = split(self.tables.as_deref())
            .into_iter()
            .filter(|table| !table.is_empty())
            .collect();
        if tables.is_empty() {
            tables = list_tables(self.database.as_deref()).await?;
        }
        let prerun = split(self.prerun.as_deref());
        let postrun = split(self.postrun.as_deref());

        let read = ReadOptions {
            connection: self.database.clone(),
            max: self.max.filter(|max| *max > 0),
            skip: self.skip.filter(|skip| *skip > 0),
            exclude: split(self.exclude.as_deref()),
            order_by: self.orderby.clone().filter(|column| !column.is_empty()),
            direction,
            where_clause: self.where_clause.clone(),
        };
        let stub = read_stub(config, &base)?;

        if self.clean {
            clean(&directory)?;
        }

        let mut failed = false;
        for (index, table) in tables.iter().enumerate() {
            let mut options = SeederOptions::default();
            options.prefix.clone_from(&self.classnameprefix);
            options.suffix.clone_from(&self.classnamesuffix);
            options.connection.clone_from(&self.database);
            options.chunk_size = self
                .chunksize
                .filter(|size| *size > 0)
                .unwrap_or_else(|| config.chunk());
            options.prerun = nth(&prerun, index);
            options.postrun = nth(&postrun, index);
            options.skip_fk_checks = self.skip_fk_checks;
            options.reset_sequences = self.reset_sequences;
            options.blob_format = blob_format;
            options.stub.clone_from(&stub);

            let name = seeder_name(table, options.prefix.as_deref(), options.suffix.as_deref())?;
            let file = directory.join(format!("{name}.rs"));
            if file.exists() && !self.force {
                let question = format!("File {name}.rs already exists. Do you wish to override it?");
                if !console.confirm(question).default(false).await.unwrap_or(false) {
                    continue;
                }
            }

            let generated = generate_table(table, &read, &options).await?;
            write(&file, &generated.source)?;
            if !self.noregister {
                match register(&directory, &generated.name) {
                    Ok(()) => {}
                    Err(Error::NoDefaultSeeder) => console.warn(format!(
                        "Created {name}.rs but the seeders module has no #[seeder(default)] function to call it from."
                    )),
                    Err(error) => {
                        failed = true;
                        console.error(format!("Could not create seed file from table {table}: {error}"));
                        continue;
                    }
                }
            }
            console.info(format!("Created a seed file from table {table}"));
        }

        Ok(u8::from(failed))
    }
}
