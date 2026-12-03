//! Rust source literals for [`SeedValue`]s. Everything here is a pure function of its input.

use std::fmt::Write as _;

use crate::value::{SeedValue, ValueKind};

/// How binary values are written in the seeder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum BlobFormat {
    /// A hexadecimal string decoded by a small helper function at the end of the file.
    #[default]
    Hex,
    /// A base64 string decoded by a small helper function at the end of the file.
    Base64,
    /// A byte string literal such as `b"\x00\xff"`. Best for short values.
    Escaped,
}

impl BlobFormat {
    /// Parse `hex`, `base64` or `escaped` (also `bytes`), ignoring case.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "hex" => Some(Self::Hex),
            "base64" => Some(Self::Base64),
            "escaped" | "bytes" => Some(Self::Escaped),
            _ => None,
        }
    }
}

/// Control characters and the characters that editors and diffs hide, such as zero-width and bidirectional marks.
/// rustc itself refuses bidirectional marks in a literal, so they must be escaped.
fn needs_escape(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{ad}'
                | '\u{34f}'
                | '\u{61c}'
                | '\u{180e}'
                | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{feff}'
                | '\u{fff9}'..='\u{fffb}'
        )
}

/// A Rust string literal, with quotes, that reads back as exactly `value`.
///
/// Printable Unicode is kept as is, so non-ASCII text stays readable in the seeder.
#[must_use]
pub fn string_literal(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            character if needs_escape(character) => {
                let _ = write!(out, "\\u{{{:x}}}", u32::from(character));
            }
            character => out.push(character),
        }
    }
    out.push('"');
    out
}

/// A byte string literal such as `b"\x00abc"`.
#[must_use]
pub fn byte_string_literal(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() + 3);
    out.push_str("b\"");
    for &byte in bytes {
        match byte {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            0x20..=0x7e => out.push(char::from(byte)),
            _ => {
                let _ = write!(out, "\\x{byte:02x}");
            }
        }
    }
    out.push('"');
    out
}

/// Lowercase hexadecimal.
#[must_use]
pub fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Standard base64 with padding.
#[must_use]
pub fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let first = u32::from(chunk[0]);
        let second = u32::from(chunk.get(1).copied().unwrap_or(0));
        let third = u32::from(chunk.get(2).copied().unwrap_or(0));
        let group = (first << 16) | (second << 8) | third;
        let sextet = |shift: u32| char::from(ALPHABET[((group >> shift) & 0x3f) as usize]);
        out.push(sextet(18));
        out.push(sextet(12));
        out.push(if chunk.len() > 1 { sextet(6) } else { '=' });
        out.push(if chunk.len() > 2 { sextet(0) } else { '=' });
    }
    out
}

/// What the generated file needs beyond its imports.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Helpers {
    pub hex: bool,
    pub base64: bool,
}

const HEX_HELPER: &str = r#"
/// Decode the hexadecimal text of a binary column.
fn __blob_hex(input: &str) -> Vec<u8> {
    input
        .as_bytes()
        .chunks(2)
        .filter_map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}
"#;

const BASE64_HELPER: &str = r#"
/// Decode the base64 text of a binary column.
fn __blob_base64(input: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() / 4 * 3);
    let (mut bits, mut count) = (0_u32, 0_u32);
    for byte in input.bytes() {
        let sextet = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        bits = (bits << 6) | u32::from(sextet);
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    out
}
"#;

impl Helpers {
    pub(crate) fn source(self) -> String {
        let mut out = String::new();
        if self.hex {
            out.push_str(HEX_HELPER);
        }
        if self.base64 {
            out.push_str(BASE64_HELPER);
        }
        out
    }
}

/// The Rust type of a typed `NULL`, as written in `None::<T>`.
const fn null_type(kind: ValueKind) -> &'static str {
    match kind {
        ValueKind::Bool => "bool",
        ValueKind::Int => "i64",
        ValueKind::UInt => "u64",
        ValueKind::Float => "f64",
        ValueKind::Decimal => "laravel::numeric::Decimal",
        ValueKind::Text | ValueKind::Json => "String",
        ValueKind::Bytes => "Vec<u8>",
        ValueKind::Date => "laravel::time::civil::Date",
        ValueKind::Time => "laravel::time::civil::Time",
        ValueKind::DateTime => "laravel::time::civil::DateTime",
        ValueKind::Timestamp => "laravel::time::Timestamp",
        ValueKind::Uuid => "laravel::str::Uuid",
    }
}

fn parsed(text: &str, type_name: &str) -> String {
    format!("{}.parse::<{type_name}>()?", string_literal(text))
}

fn float_literal(value: f64) -> String {
    if value.is_nan() {
        "f64::NAN".to_owned()
    } else if value == f64::INFINITY {
        "f64::INFINITY".to_owned()
    } else if value == f64::NEG_INFINITY {
        "f64::NEG_INFINITY".to_owned()
    } else {
        // `{:?}` is the shortest text that reads back as the same `f64`, and is always a valid literal.
        format!("{value:?}")
    }
}

/// The Rust expression that rebuilds `value`.
pub(crate) fn value_expression(value: &SeedValue, blobs: BlobFormat, helpers: &mut Helpers) -> String {
    match value {
        SeedValue::Null(ValueKind::Json) => "laravel::db::Value::Json(None)".to_owned(),
        SeedValue::Null(kind) => format!("None::<{}>", null_type(*kind)),
        SeedValue::Bool(value) => value.to_string(),
        SeedValue::Int(value) => match i32::try_from(*value) {
            Ok(_) => value.to_string(),
            Err(_) => format!("{value}_i64"),
        },
        SeedValue::UInt(value) => format!("{value}_u64"),
        SeedValue::Float(value) => float_literal(*value),
        SeedValue::Decimal(text) => parsed(text, "laravel::numeric::Decimal"),
        SeedValue::Text(text) => string_literal(text),
        SeedValue::Bytes(bytes) if bytes.is_empty() => "Vec::<u8>::new()".to_owned(),
        SeedValue::Bytes(bytes) => match blobs {
            BlobFormat::Escaped => byte_string_literal(bytes),
            BlobFormat::Hex => {
                helpers.hex = true;
                format!("__blob_hex(\"{}\")", hex_encode(bytes))
            }
            BlobFormat::Base64 => {
                helpers.base64 = true;
                format!("__blob_base64(\"{}\")", base64_encode(bytes))
            }
        },
        SeedValue::Date(text) => parsed(text, "laravel::time::civil::Date"),
        SeedValue::Time(text) => parsed(text, "laravel::time::civil::Time"),
        SeedValue::DateTime(text) => parsed(text, "laravel::time::civil::DateTime"),
        SeedValue::Timestamp(text) => parsed(text, "laravel::time::Timestamp"),
        SeedValue::Uuid(text) => parsed(text, "laravel::str::Uuid"),
        SeedValue::Json(text) => format!(
            "laravel::db::Value::json(serde_json::from_str::<serde_json::Value>({})?)",
            string_literal(text)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_are_escaped_and_unicode_is_kept() {
        assert_eq!(string_literal("plain"), "\"plain\"");
        assert_eq!(string_literal("a\"b\\c"), "\"a\\\"b\\\\c\"");
        assert_eq!(string_literal("line1\nline2\r\t\0"), "\"line1\\nline2\\r\\t\\0\"");
        assert_eq!(string_literal("Özkan çğış 日本語 😀"), "\"Özkan çğış 日本語 😀\"");
        assert_eq!(string_literal("\u{7}\u{2028}\u{feff}"), "\"\\u{7}\\u{2028}\\u{feff}\"");
        // Bidirectional and zero-width marks would be invisible, or refused by rustc, inside a literal.
        assert_eq!(
            string_literal("a\u{202e}b\u{200d}c\u{2066}"),
            "\"a\\u{202e}b\\u{200d}c\\u{2066}\""
        );
        assert_eq!(string_literal("e\u{301}"), "\"e\u{301}\"");
        assert_eq!(string_literal("{{table}} #[x] 'q'"), "\"{{table}} #[x] 'q'\"");
    }

    #[test]
    fn bytes_have_three_spellings() {
        let bytes = [0x00, 0xff, b'"', b'\\', b'a', b'\n'];
        assert_eq!(byte_string_literal(&bytes), "b\"\\x00\\xff\\\"\\\\a\\n\"");
        assert_eq!(hex_encode(&bytes), "00ff225c610a");
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(&[0xfb, 0xff]), "+/8=");
    }

    #[test]
    fn numbers_read_back_exactly() {
        let mut helpers = Helpers::default();
        let mut render = |value: SeedValue| value_expression(&value, BlobFormat::Hex, &mut helpers);
        assert_eq!(render(SeedValue::Int(7)), "7");
        assert_eq!(render(SeedValue::Int(-7)), "-7");
        assert_eq!(render(SeedValue::Int(i64::MAX)), "9223372036854775807_i64");
        assert_eq!(render(SeedValue::Int(i64::MIN)), "-9223372036854775808_i64");
        assert_eq!(render(SeedValue::UInt(u64::MAX)), "18446744073709551615_u64");
        assert_eq!(render(SeedValue::Float(1.0)), "1.0");
        assert_eq!(render(SeedValue::Float(0.1)), "0.1");
        assert_eq!(render(SeedValue::Float(-2.5e-7)), "-2.5e-7");
        assert_eq!(render(SeedValue::Float(f64::MAX)), format!("{:?}", f64::MAX));
        assert_eq!(render(SeedValue::Float(f64::NAN)), "f64::NAN");
        assert_eq!(render(SeedValue::Float(f64::NEG_INFINITY)), "f64::NEG_INFINITY");
        for value in [0.1_f64, 1.0 / 3.0, 1e300, 5e-324, 123_456.789, -0.0] {
            let text = float_literal(value);
            assert_eq!(text.parse::<f64>().map(f64::to_bits), Ok(value.to_bits()), "{text}");
        }
    }

    #[test]
    fn nulls_are_typed() {
        let mut helpers = Helpers::default();
        let mut render = |value: SeedValue| value_expression(&value, BlobFormat::Hex, &mut helpers);
        assert_eq!(render(SeedValue::Null(ValueKind::Int)), "None::<i64>");
        assert_eq!(render(SeedValue::Null(ValueKind::Text)), "None::<String>");
        assert_eq!(render(SeedValue::Null(ValueKind::Bytes)), "None::<Vec<u8>>");
        assert_eq!(
            render(SeedValue::Null(ValueKind::Timestamp)),
            "None::<laravel::time::Timestamp>"
        );
        assert_eq!(
            render(SeedValue::Null(ValueKind::Json)),
            "laravel::db::Value::Json(None)"
        );
    }

    #[test]
    fn helpers_are_requested_only_when_used() {
        let mut helpers = Helpers::default();
        assert_eq!(
            value_expression(&SeedValue::Bytes(vec![1, 2]), BlobFormat::Hex, &mut helpers),
            "__blob_hex(\"0102\")"
        );
        assert!(helpers.hex && !helpers.base64);
        assert_eq!(
            value_expression(&SeedValue::Bytes(vec![]), BlobFormat::Base64, &mut helpers),
            "Vec::<u8>::new()"
        );
        assert!(!helpers.base64);
    }

    #[test]
    fn typed_values_are_parsed_at_run_time() {
        let mut helpers = Helpers::default();
        assert_eq!(
            value_expression(&SeedValue::Date("2024-02-29".into()), BlobFormat::Hex, &mut helpers),
            "\"2024-02-29\".parse::<laravel::time::civil::Date>()?"
        );
        assert_eq!(
            value_expression(&SeedValue::Decimal("19.99".into()), BlobFormat::Hex, &mut helpers),
            "\"19.99\".parse::<laravel::numeric::Decimal>()?"
        );
    }
}
