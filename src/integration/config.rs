use ::laravel::config::Section;

use crate::generator::DEFAULT_CHUNK_SIZE;
use crate::render::BlobFormat;

/// The `iseed` configuration section, read from the environment (`config/iseed.php` in the PHP package).
///
/// Override single fields in `src/app.rs` with `config.section_mut::<IseedConfig>().chunk_size = 100`.
#[derive(Clone, Debug, Section)]
pub struct IseedConfig {
    /// Where seeders are written, relative to the application's base path (iSeed's `path`).
    #[env("ISEED_PATH", default = "database/seeders")]
    pub path: String,
    /// The most rows in one `insert` statement (iSeed's `chunk_size`).
    #[env("ISEED_CHUNK_SIZE", default = 500)]
    pub chunk_size: usize,
    /// A directory with a custom `seed.stub`, relative to the base path or absolute (iSeed's `stub_path`).
    #[env("ISEED_STUB_PATH")]
    pub stub_path: Option<String>,
    /// How binary columns are written: `hex`, `base64` or `escaped`.
    #[env("ISEED_BLOB_FORMAT", default = "hex")]
    pub blob_format: String,
}

impl IseedConfig {
    /// The configured blob format, falling back to hex for an unknown value.
    #[must_use]
    pub fn blob(&self) -> BlobFormat {
        BlobFormat::parse(&self.blob_format).unwrap_or_default()
    }

    /// The chunk size, never zero.
    #[must_use]
    pub fn chunk(&self) -> usize {
        if self.chunk_size == 0 {
            DEFAULT_CHUNK_SIZE
        } else {
            self.chunk_size
        }
    }
}
