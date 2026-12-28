//! What a version has brought, as the changelog says it.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

/// The part of the changelog about a version, without its heading, which the page of the release has already.
pub fn of(changelog: &Path, version: &str) -> Result<String> {
    let text = fs::read_to_string(changelog).with_context(|| format!("cannot read {}", changelog.display()))?;
    let part = part(&text, version).with_context(|| format!("{} has no part about {version}", changelog.display()))?;
    Ok(format!("{part}\n\n[How to install it](https://ori-lang.com/try/)\n"))
}

fn part<'t>(text: &'t str, version: &str) -> Option<&'t str> {
    let mut parts = text.split("\n## ").skip(1);
    let (_, part) = parts.find(|part| part.split_whitespace().next() == Some(version))?.split_once('\n')?;
    Some(part.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_part_about_a_version_ends_where_the_next_one_begins() {
        let text = "# Changelog\n\n## 0.10.0 (2030-01-02): Second\n\nFaster.\n\n### Mended\n\n- all\n\n## 0.1.0 (2030-01-01): First\n\nIt works.\n";
        assert_eq!(part(text, "0.1.0"), Some("It works."));
        assert_eq!(part(text, "0.10.0"), Some("Faster.\n\n### Mended\n\n- all"));
        assert_eq!(part(text, "0.1"), None);
    }
}
