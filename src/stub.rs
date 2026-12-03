use crate::error::{Error, Result};

/// The built-in seeder template, with the same placeholders a custom stub may use.
pub const DEFAULT_STUB: &str = r#"{{imports}}

/// Auto generated seed file for the `{{table}}` table.
#[seeder]
pub async fn {{function}}() -> laravel::Result<()> {
{{prerun_event}}{{statements}}{{postrun_event}}    Ok(())
}
{{helpers}}"#;

/// The placeholders a stub may use.
pub const PLACEHOLDERS: [&str; 10] = [
    "imports",
    "function",
    "class",
    "table",
    "connection",
    "statements",
    "insert_statements",
    "prerun_event",
    "postrun_event",
    "helpers",
];

/// The values for the placeholders. Each block already carries its own indentation and trailing newline.
pub(crate) struct Parts<'a> {
    pub imports: &'a str,
    pub function: &'a str,
    pub table: &'a str,
    pub connection: &'a str,
    pub statements: &'a str,
    pub inserts: &'a str,
    pub prerun: &'a str,
    pub postrun: &'a str,
    pub helpers: &'a str,
}

/// Replace every `{{placeholder}}` in `stub`. Text that is not a known placeholder is an error, so a typo in a
/// custom stub is reported instead of silently written into the seeder.
pub(crate) fn fill(stub: &str, parts: &Parts<'_>) -> Result<String> {
    let mut out = String::with_capacity(stub.len() + parts.statements.len());
    let mut rest = stub;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            out.push_str(&rest[start..]);
            return Ok(out);
        };
        let name = after[..end].trim();
        let value = match name {
            "imports" => parts.imports,
            "function" | "class" => parts.function,
            "table" => parts.table,
            "connection" => parts.connection,
            "statements" => parts.statements,
            "insert_statements" => parts.inserts,
            "prerun_event" => parts.prerun,
            "postrun_event" => parts.postrun,
            "helpers" => parts.helpers,
            // Rust code such as `format!("{{x}}")` inside a stub is not ours: only identifiers are placeholders.
            other if other.is_empty() || !other.chars().all(|c| c.is_ascii_lowercase() || c == '_') => {
                out.push_str("{{");
                rest = after;
                continue;
            }
            other => return Err(Error::UnknownPlaceholder(other.to_owned())),
        };
        out.push_str(value);
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}
