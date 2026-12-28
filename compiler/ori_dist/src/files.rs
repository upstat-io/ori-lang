//! Folders for the steps, which leave nothing behind.

use std::io::ErrorKind;
use std::path::Path;

use anyhow::{Context, Result};

/// Makes a folder in which there is nothing.
pub fn empty(folder: &Path) -> Result<()> {
    remove(folder)?;
    std::fs::create_dir_all(folder).with_context(|| format!("cannot create {}", folder.display()))
}

/// Deletes a folder with everything in it, if it is there.
pub fn remove(folder: &Path) -> Result<()> {
    match std::fs::remove_dir_all(folder) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(error).with_context(|| format!("cannot delete {}", folder.display()))
        }
        _ => Ok(()),
    }
}

/// Moves a file to another place on the same disk.
pub fn take(file: &Path, to: &Path) -> Result<()> {
    std::fs::rename(file, to).with_context(|| format!("cannot move {} to {}", file.display(), to.display()))
}
