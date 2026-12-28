//! Takes the tasks and their published programs from the collection, at the one commit that the settings name.

use std::path::Path;

use anyhow::{Context, Result, ensure};
use serde::Serialize;

use crate::files;
use crate::git::{Entry, Git};
use crate::programs::PUBLISHED;
use crate::records::Task;
use crate::tables::Collection;

/// The table of tasks.
pub(crate) const TASKS: &str = "tasks.toml";
/// Where the wiki shows a task.
const WIKI: &str = "https://rosettacode.org/wiki/";

/// What was found.
#[derive(Debug, PartialEq, Eq)]
pub struct Imported {
    pub tasks: usize,
    pub programs: usize,
}

/// What a file in the collection is.
#[derive(Debug, PartialEq, Eq)]
enum What {
    /// The sheet that says which page a task comes from.
    Sheet,
    Program(String),
}

#[derive(Serialize)]
struct Tasks {
    task: Vec<Task>,
}

/// Replaces the table of tasks and all published programs in the folder of this crate. `scratch` is lost.
pub fn import(collection: &Collection, folder: &Path, scratch: &Path) -> Result<Imported> {
    files::empty(scratch)?;
    let git = Git::fetch(scratch, &collection.source.url, &collection.source.commit)?;
    let files = git.files(&collection.source.commit, &["Task"])?;
    let (wanted, about): (Vec<Entry>, Vec<_>) =
        files.into_iter().filter_map(|entry| wanted(&entry.path, collection).map(|about| (entry, about))).unzip();
    ensure!(!wanted.is_empty(), "the collection holds no task from {} to {}", collection.first, collection.last);
    git.fetch_contents(&wanted)?;
    let contents = git.contents(&wanted)?;

    let published = folder.join(PUBLISHED);
    clear_programs(&published)?;
    let mut tasks = vec![];
    let mut programs = 0;
    for ((task, what), content) in about.iter().zip(contents) {
        match what {
            What::Sheet => tasks.push(self::task(task, &String::from_utf8_lossy(&content))?),
            What::Program(name) => {
                let place = published.join(task);
                std::fs::create_dir_all(&place)?;
                std::fs::write(place.join(name), content)?;
                programs += 1;
            }
        }
    }
    tasks.sort_by(|a, b| a.id.cmp(&b.id));
    let imported = Imported { tasks: tasks.len(), programs };
    let head = "# The tasks, as `benchmarks import` found them in the collection.\n\n";
    let table = toml::to_string(&Tasks { task: tasks })?;
    std::fs::write(folder.join(TASKS), format!("{head}{table}")).context("cannot write the table of tasks")?;
    files::remove(scratch)?;
    Ok(imported)
}

/// Removes the programs of an earlier import. The files beside them say under which licence they stand.
fn clear_programs(published: &Path) -> Result<()> {
    std::fs::create_dir_all(published)?;
    for entry in std::fs::read_dir(published)? {
        let path = entry?.path();
        if path.is_dir() {
            files::remove(&path)?;
        }
    }
    Ok(())
}

/// The task that a file of the collection belongs to, and what it is, if it is wanted at all.
fn wanted(path: &str, collection: &Collection) -> Option<(String, What)> {
    let parts: Vec<&str> = path.split('/').collect();
    let (task, what) = match parts.as_slice() {
        ["Task", task, "00-META.yaml"] => (task, What::Sheet),
        ["Task", task, language, program] if *language == collection.language && program.ends_with(".rs") => {
            (task, What::Program(program.to_string()))
        }
        _ => return None,
    };
    let is_wanted = task.starts_with(|first| (collection.first..=collection.last).contains(&first));
    is_wanted.then(|| (task.to_string(), what))
}

/// Reads the sheet of a task, which names its page.
fn task(id: &str, sheet: &str) -> Result<Task> {
    let page = sheet.lines().find_map(|line| line.strip_prefix("from:")).map(str::trim);
    let page = page.and_then(|page| page.split_once("/wiki/")).map(|(_, page)| page);
    let page = page.with_context(|| format!("the sheet of {id} does not say where the task comes from"))?;
    Ok(Task { id: id.into(), title: page.replace('_', " "), url: format!("{WIKI}{}", escaped(page)) })
}

/// Text as it may stand in an address.
fn escaped(text: &str) -> String {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-._~/:!$&'()*,;=@".contains(&byte);
    text.bytes().map(|byte| if plain(byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::Source;

    #[test]
    fn only_sheets_and_programs_of_the_wanted_tasks_are_taken() {
        let source = Source { name: "Tasks".into(), url: String::new(), commit: String::new(), license: "none".into() };
        let (language, editions, failing) = ("Rust".into(), vec![], [].into());
        let collection = Collection { source, first: 'A', last: 'B', language, editions, failing };
        let program = |task: &str, name: &str| Some((task.to_string(), What::Program(name.to_string())));
        let cases = [
            ("Task/A+B/00-META.yaml", Some(("A+B".to_string(), What::Sheet))),
            ("Task/A+B/Rust/a+b-1.rs", program("A+B", "a+b-1.rs")),
            ("Task/B-tree/Rust/b-tree.rs", program("B-tree", "b-tree.rs")),
            ("Task/A+B/C/a+b.c", None),
            ("Task/A+B/C/a+b.rs", None),
            ("Task/A+B/00-TASK.txt", None),
            ("Task/A+B/Rust/data/more.rs", None),
            ("Task/B-tree/Rust/notes.txt", None),
            ("Task/Comments/Rust/comments.rs", None),
            ("Task/Comments/00-META.yaml", None),
            ("Lang/A/Rust/a.rs", None),
        ];
        for (path, expected) in cases {
            assert_eq!(wanted(path, &collection), expected, "{path}");
        }
    }

    #[test]
    fn a_task_is_named_after_its_page() {
        let sheet = "---\nfrom: http://rosettacode.org/wiki/Erdős–Woods_numbers/All\nnote: x\n";
        let task = task("Erd-s", sheet).unwrap();
        assert_eq!((task.title.as_str(), task.id.as_str()), ("Erdős–Woods numbers/All", "Erd-s"));
        assert_eq!(task.url, "https://rosettacode.org/wiki/Erd%C5%91s%E2%80%93Woods_numbers/All");
        assert!(super::task("x", "note: x\n").is_err());
    }
}
