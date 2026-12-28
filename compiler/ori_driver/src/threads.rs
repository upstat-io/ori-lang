//! How many threads a crate is worth, where the command line does not say.

use std::num::NonZero;
use std::path::{Path, PathBuf};

use rustc_session::config::Input;

use crate::sources::Sources;

/// So many bytes of source keep one more thread busy. With less, handing out the work costs more than it saves.
const SOURCE_FOR_ONE: usize = 32 * 1024;
/// More bring nothing, since some steps of the front end run on one thread only.
const MOST: usize = 16;

/// `None` stands for a single thread, which then needs no locks either.
pub fn for_crate(program: &Input, sources: &mut Sources) -> Option<NonZero<usize>> {
    let size = match program {
        Input::File(root) => source_size(root, MOST * SOURCE_FOR_ONE, sources),
        Input::Str { input, .. } => input.len(),
    };
    let worth = NonZero::new((size / SOURCE_FOR_ONE).min(MOST)).filter(|threads| threads.get() > 1)?;
    // Counting the cores takes a look into several files of the system, so small crates go without.
    let cores = std::thread::available_parallelism().ok()?;
    Some(worth.min(cores)).filter(|threads| threads.get() > 1)
}

/// The size of a file and of the modules that it names, and they in turn, as far as that can be told without reading them
/// as Rust. Stops as soon as there is enough of it.
fn source_size(root: &Path, enough: usize, sources: &mut Sources) -> usize {
    let mut open: Vec<(PathBuf, PathBuf)> = vec![(root.to_path_buf(), root.with_file_name(""))];
    let mut size = 0;
    while size < enough
        && let Some((file, folder)) = open.pop()
    {
        // Whether the front end asks for a module is not certain yet. A file does not mind, and a pipe would.
        if file != root && !file.is_file() {
            continue;
        }
        // The front end says it if there is something wrong with a file.
        let Some(text) = sources.read_ahead(&file) else { continue };
        size += text.len();
        open.extend(modules(text).flat_map(|name| {
            let inside = folder.join(name);
            [(inside.with_extension("rs"), inside.clone()), (inside.join("mod.rs"), inside)]
        }));
    }
    size
}

/// The modules that have files of their own.
fn modules(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter_map(|line| {
        let (before, name) = line.trim().strip_suffix(';')?.split_once("mod ")?;
        (before.is_empty() || before.starts_with("pub")).then_some(name.trim())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modules_in_files_of_their_own_are_found() {
        let text =
            "mod one;\n    pub mod two;\npub(crate) mod three;\nmod here {\n}\n// mod no;\nlet mod_ = 1;\nuse a::b;\n";
        assert_eq!(modules(text).collect::<Vec<_>>(), ["one", "two", "three"]);
    }

    #[test]
    fn the_files_of_modules_count_as_well() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs");
        let size = |name: &str| std::fs::metadata(folder.join(name)).unwrap().len() as usize;
        let root = folder.join("numbers.rs");
        let mut sources = Sources::default();
        assert_eq!(source_size(&root, usize::MAX, &mut sources), size("numbers.rs") + size("shared/mod.rs"));
        assert_eq!(source_size(&root, 1, &mut sources), size("numbers.rs"));
        assert_eq!(for_crate(&Input::File(root), &mut sources), None);
    }
}
