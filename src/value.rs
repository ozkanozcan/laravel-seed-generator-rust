/// The logical type of a column, used to write a typed `NULL` so every backend binds it as the right SQL type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ValueKind {
    /// Boolean.
    Bool,
    /// Signed integer.
    Int,
    /// Unsigned integer above `i64::MAX`.
    UInt,
    /// Floating point.
    Float,
    /// Exact decimal.
    Decimal,
    /// Text.
    Text,
    /// Binary data.
    Bytes,
    /// Calendar date.
    Date,
    /// Time of day.
    Time,
    /// Local date and time.
    DateTime,
    /// Instant on the UTC timeline.
    Timestamp,
    /// JSON document.
    Json,
    /// UUID.
    Uuid,
}

/// One cell of a table, independent of any database driver.
///
/// Temporal, decimal, JSON and UUID values hold their canonical text. The generator writes them as typed values
/// (`"2024-02-29".parse::<Date>()?`), so PostgreSQL and MySQL bind the right type. Backends that store them as text
/// (SQLite) can use [`SeedValue::Text`] instead and keep the stored text byte for byte.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum SeedValue {
    /// SQL `NULL` in a column of the given kind.
    Null(ValueKind),
    /// Boolean.
    Bool(bool),
    /// Signed integer.
    Int(i64),
    /// Unsigned integer; use it for values above `i64::MAX`.
    UInt(u64),
    /// Floating point.
    Float(f64),
    /// Exact decimal, as text such as `19.99`.
    Decimal(String),
    /// Text.
    Text(String),
    /// Binary data.
    Bytes(Vec<u8>),
    /// Calendar date, `YYYY-MM-DD`.
    Date(String),
    /// Time of day, `HH:MM:SS` with optional fraction.
    Time(String),
    /// Local date and time, `YYYY-MM-DDTHH:MM:SS` with optional fraction.
    DateTime(String),
    /// Instant, RFC 3339 such as `2024-02-29T15:30:00Z`.
    Timestamp(String),
    /// A JSON document as text.
    Json(String),
    /// A UUID in hyphenated form.
    Uuid(String),
}

impl SeedValue {
    /// The kind of this value.
    #[must_use]
    pub const fn kind(&self) -> ValueKind {
        match self {
            Self::Null(kind) => *kind,
            Self::Bool(_) => ValueKind::Bool,
            Self::Int(_) => ValueKind::Int,
            Self::UInt(_) => ValueKind::UInt,
            Self::Float(_) => ValueKind::Float,
            Self::Decimal(_) => ValueKind::Decimal,
            Self::Text(_) => ValueKind::Text,
            Self::Bytes(_) => ValueKind::Bytes,
            Self::Date(_) => ValueKind::Date,
            Self::Time(_) => ValueKind::Time,
            Self::DateTime(_) => ValueKind::DateTime,
            Self::Timestamp(_) => ValueKind::Timestamp,
            Self::Json(_) => ValueKind::Json,
            Self::Uuid(_) => ValueKind::Uuid,
        }
    }

    /// Whether this is SQL `NULL`.
    #[must_use]
    pub const fn is_null(&self) -> bool {
        matches!(self, Self::Null(_))
    }
}

impl From<bool> for SeedValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i64> for SeedValue {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<i32> for SeedValue {
    fn from(value: i32) -> Self {
        Self::Int(i64::from(value))
    }
}

impl From<f64> for SeedValue {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

impl From<&str> for SeedValue {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

impl From<String> for SeedValue {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<Vec<u8>> for SeedValue {
    fn from(value: Vec<u8>) -> Self {
        Self::Bytes(value)
    }
}
