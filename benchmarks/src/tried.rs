//! What is known of each published program because somebody has tried it with rustc: which edition it needs, and why nothing
//! can be compared with it, if that is so. A run does not have to find that out again.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::tables;

/// The name of the table, in the folder of the published programs.
pub(crate) const TRIED: &str = "tried.toml";

/// What has come of trying them.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tried {
    /// What the rustc says about its version that they were tried with.
    pub rustc: String,
    pub edition: BTreeMap<String, String>,
    /// The reasons for each program that is no reference.
    pub unfit: BTreeMap<String, Vec<String>>,
}

impl Tried {
    /// Reads the table that lies beside the programs.
    pub fn read(published: &Path) -> Result<Tried> {
        tables::read(&published.join(TRIED))
    }

    /// Writes that table.
    pub fn write(&self, published: &Path) -> Result<()> {
        let head = "# What `benchmarks try` has found out about the published programs: with which rustc, the edition that each of them\n\
                    # needs, and why nothing can be compared with some of them.\n\n";
        let table = toml::to_string(self)?;
        std::fs::write(published.join(TRIED), format!("{head}{table}")).context("cannot write what was tried")
    }

    /// Refuses any other rustc than the one that the programs were tried with.
    pub(crate) fn holds_for(&self, rustc: &str) -> Result<()> {
        ensure!(
            self.rustc == rustc,
            "the published programs were tried with rustc {}, and this one is {rustc}. Run `benchmarks try`",
            self.rustc
        );
        Ok(())
    }
}
