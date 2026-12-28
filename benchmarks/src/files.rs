//! Files and folders: the sources that are built, what a build leaves behind, and what its program consists of.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use object::{Object, ObjectSection, SectionFlags, elf};
use rustix::fs::{CWD, RenameFlags, renameat_with};

/// Clears a folder, or makes a new one.
pub(crate) fn empty(folder: &Path) -> Result<()> {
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

/// Writes a file beside the one that is there and puts it into its place, so that there is always a whole one.
pub fn replace(file: &Path, text: &str) -> Result<()> {
    save(file, text, RenameFlags::empty())
}

/// Recovery may have succeeded already before the connection broke again.
pub(crate) fn recover(file: &Path, text: &str) -> Result<()> {
    if file.symlink_metadata().is_ok_and(|data| data.is_file()) && std::fs::read_to_string(file)? == text {
        return Ok(());
    }
    save(file, text, RenameFlags::NOREPLACE)
}

fn save(file: &Path, text: &str, flags: RenameFlags) -> Result<()> {
    let why = || format!("cannot write {}", file.display());
    // An earlier writer may have stopped here, or the name may belong to somebody else.
    let mut beside = file.with_added_extension("new");
    let mut number = 0;
    let mut writing = loop {
        match File::create_new(&beside) {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                number += 1;
                beside = file.with_added_extension(format!("new{number}"));
            }
            opened => break opened.with_context(why)?,
        }
    };
    let saved = writing
        .write_all(text.as_bytes())
        .and_then(|()| renameat_with(CWD, &beside, CWD, file, flags).map_err(std::io::Error::from));
    if saved.is_err() {
        std::fs::remove_file(&beside).with_context(why)?;
    }
    saved.with_context(why)
}

/// Copies a folder with everything in it.
pub(crate) fn copy(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to).with_context(|| format!("cannot create {}", to.display()))?;
    for entry in std::fs::read_dir(from).with_context(|| format!("cannot look into {}", from.display()))? {
        let entry = entry?;
        let (from, to) = (entry.path(), to.join(entry.file_name()));
        if from.is_dir() {
            copy(&from, &to)?;
        } else {
            std::fs::copy(&from, &to).with_context(|| format!("cannot copy {}", from.display()))?;
        }
    }
    Ok(())
}

/// The bytes of all files below a folder.
pub(crate) fn size(folder: &Path) -> Result<u64> {
    let mut bytes = 0;
    for entry in std::fs::read_dir(folder).with_context(|| format!("cannot look into {}", folder.display()))? {
        let entry = entry?;
        let data = entry.metadata()?;
        bytes += if data.is_dir() { size(&entry.path())? } else { data.len() };
    }
    Ok(bytes)
}

/// The source files in a folder, in the order of their names.
pub fn sources(folder: &Path) -> Result<Vec<PathBuf>> {
    let entries = std::fs::read_dir(folder).with_context(|| format!("cannot look into {}", folder.display()))?;
    let mut files = entries.map(|entry| Ok(entry?.path())).collect::<Result<Vec<_>>>()?;
    files.retain(|file| file.extension().is_some_and(|extension| extension == "rs"));
    files.sort();
    Ok(files)
}

/// The name of a source file without what says that it is one.
pub fn stem(file: &Path) -> Result<String> {
    let stem = file.file_stem().and_then(|stem| stem.to_str());
    Ok(stem.with_context(|| format!("{} has no name that can be read", file.display()))?.to_string())
}

/// Some published programs hold bytes that belong to no character. What cannot be read is replaced, as in any editor.
pub(crate) fn text(file: &Path) -> Result<String> {
    let bytes = std::fs::read(file).with_context(|| format!("cannot read {}", file.display()))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// How many bytes of a program are code, data and debug information. What is no program in the usual format has none of
/// these.
pub(crate) fn parts(program: &[u8]) -> BTreeMap<&'static str, f64> {
    let Ok(file) = object::File::parse(program) else {
        return BTreeMap::new();
    };
    let mut parts = BTreeMap::from([("code", 0.0), ("data", 0.0), ("debug", 0.0)]);
    for section in file.sections() {
        let SectionFlags::Elf { sh_flags, .. } = section.flags() else {
            continue;
        };
        // What is only set aside in memory takes no room in the file.
        let bytes = section.file_range().map_or(0, |(_, bytes)| bytes) as f64;
        let is_debug = section.name_bytes().is_ok_and(|name| name.starts_with(b".debug") || name.starts_with(b".gdb"));
        let part = match (sh_flags.contains(elf::SHF_EXECINSTR), sh_flags.contains(elf::SHF_ALLOC)) {
            (true, _) => "code",
            (false, true) => "data",
            (false, false) if is_debug => "debug",
            _ => continue,
        };
        *parts.get_mut(part).expect("all three are there") += bytes;
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_no_program_has_no_parts() {
        assert_eq!(parts(b""), BTreeMap::new());
        assert_eq!(parts(b"#!/bin/sh\necho x\n"), BTreeMap::new());
        assert_eq!(parts(b"\x7fELF\x02\x01\x01"), BTreeMap::new());
    }

    #[test]
    fn the_program_that_runs_now_has_all_parts() {
        let this = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        let parts = parts(&this);
        assert!(parts.values().all(|bytes| *bytes > 1e4), "{parts:?}");
        assert!(parts.values().sum::<f64>() < this.len() as f64);
        // A program that is cut off somewhere is no reason to stop.
        for at in [64, 1000, this.len() / 2] {
            super::parts(&this[..at]);
        }
    }
}
