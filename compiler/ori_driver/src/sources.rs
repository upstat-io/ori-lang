//! Reads the files of a crate, each of them once.
//!
//! How many threads a crate is worth has to be known before the front end begins, and that takes a look into its files.
//! Some of them cannot be read a second time: a pipe is empty then, or waits for somebody who writes. So what has been
//! read before is kept until the front end asks for it.

use std::collections::HashMap;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use rustc_span::source_map::{FileLoader, RealFileLoader};

#[derive(Default)]
pub struct Sources {
    /// The text of each file that has been read before its time, or why there is none.
    ahead: Mutex<HashMap<PathBuf, io::Result<String>>>,
    /// Where to note what the front end is told, if somebody wants to know.
    notes: Option<Arc<Mutex<Told>>>,
}

/// What the front end has asked about files, and what it was told. As long as the answers stay the same, so does the
/// crate.
#[derive(Default)]
pub struct Told {
    pub texts: Vec<(PathBuf, String)>,
    /// Files that are part of the crate as they are, whatever is in them.
    pub others: Vec<PathBuf>,
    pub are_there: Vec<(PathBuf, bool)>,
}

impl Sources {
    /// Notes from now on what the front end is told.
    pub fn note(&mut self) -> Arc<Mutex<Told>> {
        Arc::clone(self.notes.get_or_insert_default())
    }

    fn noted(&self, note: impl FnOnce(&mut Told)) {
        if let Some(notes) = &self.notes {
            note(&mut notes.lock().unwrap_or_else(PoisonError::into_inner));
        }
    }

    /// Reads a file that the front end is going to ask for. `None` if there is no text in it.
    pub fn read_ahead(&mut self, path: &Path) -> Option<&str> {
        let text = RealFileLoader.read_file(path);
        if text.as_ref().is_err_and(|error| error.kind() == ErrorKind::NotFound) {
            return None;
        }
        let ahead = self.ahead.get_mut().unwrap_or_else(PoisonError::into_inner);
        ahead.entry(path.into()).insert_entry(text).into_mut().as_deref().ok()
    }
}

impl FileLoader for Sources {
    fn file_exists(&self, path: &Path) -> bool {
        let is_there = RealFileLoader.file_exists(path);
        self.noted(|told| told.are_there.push((path.into(), is_there)));
        is_there
    }

    fn read_file(&self, path: &Path) -> io::Result<String> {
        let ahead = self.ahead.lock().unwrap_or_else(PoisonError::into_inner).remove(path);
        let text = ahead.unwrap_or_else(|| RealFileLoader.read_file(path))?;
        self.noted(|told| told.texts.push((path.into(), text.clone())));
        Ok(text)
    }

    fn read_binary_file(&self, path: &Path) -> io::Result<Arc<[u8]>> {
        let bytes = RealFileLoader.read_binary_file(path)?;
        self.noted(|told| told.others.push(path.into()));
        Ok(bytes)
    }

    fn current_directory(&self) -> io::Result<PathBuf> {
        RealFileLoader.current_directory()
    }
}
