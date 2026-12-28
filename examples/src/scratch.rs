//! A folder for what is built.

use std::path::{Path, PathBuf};
use std::{fs, process};

use anyhow::{Context, Result};

/// It goes when nobody needs it any more.
pub struct Scratch(PathBuf);

impl Scratch {
    pub fn new(name: &str) -> Result<Scratch> {
        let folder =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../.local/examples").join(format!("{}-{name}", process::id()));
        fs::create_dir_all(&folder).with_context(|| format!("cannot create {}", folder.display()))?;
        Ok(Scratch(folder.canonicalize()?))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        #[expect(
            clippy::let_underscore_must_use,
            reason = "nothing depends on it, and what stays behind lies in a folder that is cleared from time to time"
        )]
        let _ = fs::remove_dir_all(&self.0);
    }
}
