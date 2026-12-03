use crate::error::{Error, Result};

/// `CamelCase`, `kebab-case` and `snake_case` text as `snake_case` words joined by `_`, ASCII only.
fn snake(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 4);
    let mut previous_lower = false;
    for character in text.chars() {
        if character.is_ascii_alphanumeric() {
            if character.is_ascii_uppercase() && previous_lower {
                out.push('_');
            }
            out.push(character.to_ascii_lowercase());
            previous_lower = character.is_ascii_lowercase() || character.is_ascii_digit();
        } else {
            if !out.ends_with('_') && !out.is_empty() {
                out.push('_');
            }
            previous_lower = false;
        }
    }
    out.trim_matches('_').to_owned()
}

/// The seeder function name for a table, the Rust spelling of iSeed's `{Prefix}{Table}Table{Suffix}Seeder` class.
///
/// `users` becomes `users_table_seeder`; with the prefix `Customized` and the suffix `Backup` it becomes
/// `customized_users_table_backup_seeder`. The name is also the seeder's name for `db:seed` and its file name.
///
/// # Errors
///
/// Returns [`Error::InvalidName`] when the table name has no letters or digits.
pub fn seeder_name(table: &str, prefix: Option<&str>, suffix: Option<&str>) -> Result<String> {
    let table_part = snake(table);
    if table_part.is_empty() {
        return Err(Error::InvalidName {
            name: table.to_owned(),
            reason: "a table name needs at least one letter or digit",
        });
    }

    let mut parts = Vec::new();
    parts.extend(prefix.map(snake).filter(|part| !part.is_empty()));
    parts.push(table_part);
    parts.push("table".to_owned());
    parts.extend(suffix.map(snake).filter(|part| !part.is_empty()));
    parts.push("seeder".to_owned());

    let name = parts.join("_");
    Ok(if name.starts_with(|character: char| character.is_ascii_digit()) {
        format!("_{name}")
    } else {
        name
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_follow_the_iseed_pattern() {
        assert_eq!(
            seeder_name("users", None, None).ok().as_deref(),
            Some("users_table_seeder")
        );
        assert_eq!(
            seeder_name("blog_posts", None, None).ok().as_deref(),
            Some("blog_posts_table_seeder")
        );
        assert_eq!(
            seeder_name("my_table", Some("Customized"), None).ok().as_deref(),
            Some("customized_my_table_table_seeder")
        );
        assert_eq!(
            seeder_name("my_table", None, Some("Customizations")).ok().as_deref(),
            Some("my_table_table_customizations_seeder")
        );
        assert_eq!(
            seeder_name("users", Some("MyPrefix"), Some("v2")).ok().as_deref(),
            Some("my_prefix_users_table_v2_seeder")
        );
    }

    #[test]
    fn odd_table_names_still_make_identifiers() {
        assert_eq!(
            seeder_name("2fa-codes", None, None).ok().as_deref(),
            Some("_2fa_codes_table_seeder")
        );
        assert_eq!(
            seeder_name("Blog.Posts", None, None).ok().as_deref(),
            Some("blog_posts_table_seeder")
        );
        assert!(seeder_name("___", None, None).is_err());
        assert!(seeder_name("", None, None).is_err());
    }
}
