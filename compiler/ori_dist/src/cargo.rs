//! Calls Cargo.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, ensure};

use crate::recipe::Recipe;

/// Where the program is to run. Named, so that no flag reaches what only runs during the build.
const TARGET: &str = "x86_64-unknown-linux-gnu";
const PROFILE: &str = "dist";
/// Stands between two flags in the variable that Cargo takes them from.
const SEPARATOR: &str = "\u{1f}";

/// Builds the program of the recipe with these flags besides its own, and says where it lies.
pub fn build(recipe: &Recipe, flags: &[String], folder: &Path) -> Result<PathBuf> {
    let flags: Vec<&str> = recipe.flags.iter().chain(flags).map(String::as_str).collect();
    let mut cargo = Command::new("cargo");
    cargo.args(["build", "--locked", "--profile", PROFILE, "--target", TARGET, "--package", &recipe.package]);
    cargo.arg("--target-dir").arg(folder).current_dir(&recipe.workspace).stdin(Stdio::null());
    cargo.env("CARGO_ENCODED_RUSTFLAGS", flags.join(SEPARATOR));
    let status = cargo.status().context("cannot start cargo")?;
    ensure!(status.success(), "{} cannot be built", recipe.package);
    Ok(folder.join(TARGET).join(PROFILE).join(&recipe.program))
}
