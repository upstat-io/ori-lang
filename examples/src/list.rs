//! The list of the examples, and what is expected of each.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct List {
    pub example: Vec<Example>,
    pub missing: Vec<Missing>,
    #[serde(default)]
    pub picture: Vec<Picture>,
}

/// A program that shows one thing that Rust can do.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Example {
    /// Its file in `programs`, without the ending.
    pub name: String,
    pub title: String,
    /// What the notes of the version call it.
    pub named: Option<String>,
    /// The exit status, or the signal as a negative number, of a program that works.
    #[serde(default)]
    pub ends: i32,
    #[serde(default)]
    pub prints: String,
    /// The version that is to bring what it needs. Before that, ori may refuse it.
    pub comes: Option<String>,
    /// The code of the error that it has to be refused with, for a program that is wrong.
    pub wrong: Option<String>,
}

/// Something that no single program can show, because it is about how ori is called.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Missing {
    pub title: String,
    /// The options that ori refuses for as long as it is missing.
    pub asks: Vec<String>,
    pub comes: String,
}

/// A function whose way through the compiler is shown.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Picture {
    pub name: String,
    pub program: String,
    pub function: String,
    #[serde(default)]
    pub options: Vec<String>,
}

fn folder() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// Where the program with this name lies.
pub fn source(name: &str) -> PathBuf {
    folder().join("programs").join(name).with_extension("rs")
}

impl List {
    pub fn read() -> Result<List> {
        let path = folder().join("examples.toml");
        let text = fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
        toml::from_str(&text).with_context(|| format!("{} is not valid", path.display()))
    }
}
