//! Registering generated seeders in `database/seeders/mod.rs`, the Rust counterpart of iSeed editing
//! `DatabaseSeeder.php`. These are pure text transformations, so they are tested without touching a file.

use crate::error::{Error, Result};

/// The start of the section that holds the generated calls, like iSeed's `#iseed_start`.
pub const SECTION_START: &str = "// iseed_start";
/// The end of the section that holds the generated calls, like iSeed's `#iseed_end`.
pub const SECTION_END: &str = "// iseed_end";

/// A new `mod.rs` for applications that have no seeders module yet: a default `database` seeder with an iSeed
/// section.
pub const NEW_MODULE: &str = r"//! Database seeders.

use laravel::db::seeder;

/// Seed the application's database.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    // iseed_start
    // iseed_end

    Ok(())
}
";

fn leading_whitespace(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}

fn is_declaration_end(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with("#[seeder")
        || trimmed.starts_with("pub async fn")
        || trimmed.starts_with("async fn")
        || trimmed.starts_with("pub fn")
        || trimmed.starts_with("fn ")
        || trimmed.starts_with("///")
}

/// Add `mod {name};` and `pub use {name}::{name};` to the seeders module, unless they are there.
#[must_use]
pub fn add_module(source: &str, name: &str) -> String {
    let module_line = format!("mod {name};");
    let reexport_line = format!("pub use {name}::{name};");
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let has = |lines: &[String], wanted: &str| lines.iter().any(|line| line.trim() == wanted);

    let header_end = lines
        .iter()
        .position(|line| is_declaration_end(line))
        .unwrap_or(lines.len());
    let last_where = |lines: &[String], prefixes: &[&str]| {
        lines[..header_end.min(lines.len())]
            .iter()
            .rposition(|line| prefixes.iter().any(|prefix| line.starts_with(prefix)))
    };

    if !has(&lines, &module_line) {
        let at = last_where(&lines, &["mod ", "pub mod "])
            .or_else(|| last_where(&lines, &["use ", "pub use "]))
            .map_or(0, |index| index + 1);
        lines.insert(at, module_line);
    }
    if !has(&lines, &reexport_line) {
        let header_end = lines
            .iter()
            .position(|line| is_declaration_end(line))
            .unwrap_or(lines.len());
        let at = lines[..header_end]
            .iter()
            .rposition(|line| line.starts_with("pub use "))
            .or_else(|| {
                lines[..header_end]
                    .iter()
                    .rposition(|line| line.starts_with("mod ") || line.starts_with("pub mod "))
            })
            .map_or(0, |index| index + 1);
        lines.insert(at, reexport_line);
    }

    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// The byte range of the body of the function after `#[seeder(default...)]`, without the braces.
fn default_seeder_body(source: &str) -> Option<(usize, usize)> {
    let mut offset = 0;
    let mut after_attribute = None;
    for line in source.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if trimmed.starts_with("#[seeder(") && trimmed.contains("default") {
            after_attribute = Some(offset + line.len());
            break;
        }
        offset += line.len();
    }
    let from = after_attribute?;
    let open = from + source[from..].find('{')?;
    let mut depth = 0_usize;
    let mut chars = source[open..].char_indices().peekable();
    let mut in_string = false;
    while let Some((index, character)) = chars.next() {
        match character {
            '\\' if in_string => {
                chars.next();
            }
            '"' => in_string = !in_string,
            '/' if !in_string && chars.peek().is_some_and(|(_, next)| *next == '/') => {
                for (_, next) in chars.by_ref() {
                    if next == '\n' {
                        break;
                    }
                }
            }
            '{' if !in_string => depth += 1,
            '}' if !in_string => {
                depth -= 1;
                if depth == 0 {
                    return Some((open + 1, open + index));
                }
            }
            _ => {}
        }
    }
    None
}

/// Add `{name}().await?;` to the default seeder: inside the iSeed section when there is one, otherwise before the
/// final `Ok(())`. Already registered seeders are left alone.
///
/// # Errors
///
/// Returns [`Error::NoDefaultSeeder`] when the module has no `#[seeder(default)]` function.
pub fn add_call(source: &str, name: &str) -> Result<String> {
    let call = format!("{name}().await?;");
    if source.lines().any(|line| line.trim() == call) {
        return Ok(source.to_owned());
    }
    let (body_start, body_end) = default_seeder_body(source).ok_or(Error::NoDefaultSeeder)?;
    let body = &source[body_start..body_end];

    let start = body.find(SECTION_START);
    let end = body.find(SECTION_END);
    let (insert_at, indent) = match (start, end) {
        (Some(start), Some(end)) if start < end => {
            let line_start = body[..end].rfind('\n').map_or(0, |index| index + 1);
            (
                body_start + line_start,
                leading_whitespace(&body[line_start..]).to_owned(),
            )
        }
        _ => match body.rfind("Ok(())") {
            Some(ok) => {
                let line_start = body[..ok].rfind('\n').map_or(0, |index| index + 1);
                (
                    body_start + line_start,
                    leading_whitespace(&body[line_start..]).to_owned(),
                )
            }
            None => {
                let line_start = body.rfind('\n').map_or(0, |index| index + 1);
                (body_start + line_start, "    ".to_owned())
            }
        },
    };

    let mut out = String::with_capacity(source.len() + call.len() + 8);
    out.push_str(&source[..insert_at]);
    out.push_str(&indent);
    out.push_str(&call);
    out.push('\n');
    out.push_str(&source[insert_at..]);
    Ok(out)
}

/// Remove everything between the iSeed section markers, like `--clean`. A module without the markers is returned
/// unchanged.
#[must_use]
pub fn clean_section(source: &str) -> String {
    let (Some(start), Some(end)) = (source.find(SECTION_START), source.find(SECTION_END)) else {
        return source.to_owned();
    };
    if start >= end {
        return source.to_owned();
    }
    let after_start = start + SECTION_START.len();
    let end_line_start = source[..end].rfind('\n').map_or(end, |index| index + 1);
    let end_indent = leading_whitespace(&source[end_line_start..]);

    format!("{}\n{end_indent}{}", &source[..after_start], &source[end..])
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODULE: &str = "//! Seeders.

use laravel::db::seeder;

mod roles;

pub use roles::roles;

/// Seed.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    roles().await?;

    Ok(())
}
";

    #[test]
    fn modules_are_added_once_next_to_the_others() {
        let once = add_module(MODULE, "users_table_seeder");
        assert!(once.contains("mod roles;\nmod users_table_seeder;\n"), "{once}");
        assert!(
            once.contains("pub use roles::roles;\npub use users_table_seeder::users_table_seeder;\n"),
            "{once}"
        );
        assert_eq!(add_module(&once, "users_table_seeder"), once);
    }

    #[test]
    fn modules_are_added_to_an_empty_header() {
        let source = "#[seeder(default)]\npub async fn database() -> laravel::Result<()> {\n    Ok(())\n}\n";
        let out = add_module(source, "a_table_seeder");
        assert!(
            out.starts_with("mod a_table_seeder;\npub use a_table_seeder::a_table_seeder;\n#[seeder"),
            "{out}"
        );
    }

    #[test]
    fn calls_go_before_the_final_ok() -> Result<()> {
        let out = add_call(MODULE, "users_table_seeder")?;
        assert!(
            out.contains("    roles().await?;\n\n    users_table_seeder().await?;\n    Ok(())"),
            "{out}"
        );
        assert_eq!(add_call(&out, "users_table_seeder")?, out);
        Ok(())
    }

    #[test]
    fn calls_go_inside_the_section_when_there_is_one() -> Result<()> {
        let out = add_call(NEW_MODULE, "users_table_seeder")?;
        assert!(
            out.contains("    // iseed_start\n    users_table_seeder().await?;\n    // iseed_end\n"),
            "{out}"
        );
        let out = add_call(&out, "posts_table_seeder")?;
        assert!(
            out.contains("    // iseed_start\n    users_table_seeder().await?;\n    posts_table_seeder().await?;\n    // iseed_end\n"),
            "{out}"
        );
        Ok(())
    }

    #[test]
    fn a_module_without_a_default_seeder_is_reported() {
        let source = "#[seeder]\npub async fn roles() -> laravel::Result<()> { Ok(()) }\n";
        assert!(matches!(add_call(source, "x_seeder"), Err(Error::NoDefaultSeeder)));
    }

    #[test]
    fn braces_in_strings_and_comments_do_not_end_the_body() -> Result<()> {
        let source = "#[seeder(default)]\npub async fn database() -> laravel::Result<()> {\n    // }\n    let x = \"}\";\n    Ok(())\n}\n";
        let out = add_call(source, "a_seeder")?;
        assert!(out.contains("    a_seeder().await?;\n    Ok(())\n}"), "{out}");
        Ok(())
    }

    #[test]
    fn clean_empties_the_section() -> Result<()> {
        let filled = add_call(&add_call(NEW_MODULE, "a_seeder")?, "b_seeder")?;
        let cleaned = clean_section(&filled);
        assert_eq!(cleaned, NEW_MODULE);
        assert_eq!(clean_section(MODULE), MODULE);
        Ok(())
    }
}
