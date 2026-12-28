//! Which versions of the C library a program asks for.
//!
//! A program that was built on a new system can ask for functions that older ones do not have. It does not start there, or, if
//! it could do without them, it starts with a complaint of the loader each time.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};

/// The oldest C library that ori is meant for. The website and the README promise it.
const OLDEST: &str = "2.34";

/// The names by which a program asks begin with this, and each of them stands in the program between two zeros.
const NAME: &str = "GLIBC_";

/// Refuses a program that asks for something that the oldest C library does not have.
pub fn check(program: &Path) -> Result<()> {
    let held = fs::read(program).with_context(|| format!("cannot read {}", program.display()))?;
    let texts = held.split(|&byte| byte == 0).filter_map(|text| std::str::from_utf8(text).ok()?.strip_prefix(NAME));
    let missing: Vec<&str> =
        texts.filter(|version| numbers(version).is_none_or(|numbers| Some(numbers) > self::numbers(OLDEST))).collect();
    let missing = missing.join(", ");
    ensure!(
        missing.is_empty(),
        "the program asks for the C library {missing}, but it has to run with {OLDEST}. An older system has to build it"
    );
    Ok(())
}

/// A version in numbers. What is none, such as the name of a feature, came with some later version.
fn numbers(version: &str) -> Option<Vec<u32>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_by_their_numbers() {
        assert!(
            numbers("2.4") < numbers(OLDEST) && numbers("2.2.5") < numbers(OLDEST) && numbers("2.39") > numbers(OLDEST)
        );
        assert_eq!(numbers("ABI_DT_RELR"), None);
    }
}
