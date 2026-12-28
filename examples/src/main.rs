//! `cargo run <file>` builds and runs every example with ori and writes down what came out, as JSON.

use std::path::PathBuf;
use std::{env, fs};

use anyhow::{Context, Result};
use ori_examples::Ori;

fn main() -> Result<()> {
    let to = env::args_os().nth(1).map(PathBuf::from).context("it needs the file to write to")?;
    let made = ori_examples::make(&Ori::find("made")?)?;
    fs::write(&to, made.text()?).with_context(|| format!("cannot write {}", to.display()))
}
