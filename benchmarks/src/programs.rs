//! The programs that are built and measured: the published ones, our own, and the large one made of these.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

use crate::files::{self, sources, stem};
use crate::large;
use crate::records::{Origin, ProgramId, Source, Task, TaskId};
use crate::tables::{self, Build, Collection, Settings};
use crate::tried::Tried;

/// The folder of our own programs. Each is named after its task's folder, in lower case.
pub(crate) const OWN: &str = "own";
/// The folder of the published programs, with one folder for each task.
pub(crate) const PUBLISHED: &str = "published";
/// The modules that our own programs share.
pub(crate) const SHARED: &str = "shared";
/// The edition that our own programs are written in.
const OWN_EDITION: &str = "2024";

/// A program that is to be built and run.
#[derive(Clone, Debug)]
pub struct Program {
    pub id: ProgramId,
    pub task: Option<TaskId>,
    pub origin: Origin,
    /// Its place in the project.
    pub file: String,
    pub url: Option<String>,
    pub edition: String,
    pub text: String,
    /// How many lines there are, with those of its modules.
    pub lines: u64,
    /// The folder of the modules that lie beside it.
    pub shared: Option<PathBuf>,
    /// Whether it ends with an error on purpose.
    pub is_failing: bool,
    /// Why nothing can be compared with it, as far as that is known already.
    pub unfit: Vec<String>,
}

impl Program {
    /// Whether it is one of those that are built with this one.
    pub(crate) fn is_for(&self, build: &Build) -> bool {
        !build.alone || self.task.is_none()
    }
}

/// All programs below the folder of this crate, with `place` as its name in the project.
pub(crate) fn all(
    folder: &Path,
    place: &str,
    settings: &Settings,
    tasks: &[Task],
    tried: &Tried,
) -> Result<Vec<Program>> {
    let mut programs = own(&folder.join(OWN), place, tasks)?;
    programs.push(large_one(&folder.join(OWN), place, settings)?);
    programs.extend(published(&folder.join(PUBLISHED), place, &settings.source, tasks, tried)?);
    Ok(programs)
}

/// Leaves only the programs with one of these texts in their name or file. Without any text, all stay.
pub(crate) fn choose(programs: &mut Vec<Program>, only: &[String]) -> Result<()> {
    let is_named = |program: &Program, text: &String| program.id.as_str().contains(text) || program.file.contains(text);
    programs.retain(|program| only.is_empty() || only.iter().any(|text| is_named(program, text)));
    ensure!(!programs.is_empty(), "there is no program like {}", only.join(" or "));
    Ok(())
}

fn own(folder: &Path, place: &str, tasks: &[Task]) -> Result<Vec<Program>> {
    let tasks: BTreeMap<String, &TaskId> =
        tasks.iter().map(|task| (task.id.as_str().to_lowercase(), &task.id)).collect();
    let shared = folder.join(SHARED);
    let shared_lines: u64 = sources(&shared)?.iter().map(|file| Ok(lines(&files::text(file)?))).sum::<Result<_>>()?;
    let program = |file: PathBuf| {
        let name = stem(&file)?;
        let task = tasks.get(&name).with_context(|| format!("{name} is not the name of a task"))?;
        let text = files::text(&file)?;
        Ok(Program {
            id: format!("{OWN}/{name}").into(),
            task: Some((*task).clone()),
            origin: Origin::Own,
            file: format!("{place}/{OWN}/{name}.rs"),
            url: None,
            edition: OWN_EDITION.to_string(),
            lines: lines(&text) + shared_lines,
            text,
            shared: Some(shared.clone()),
            is_failing: false,
            unfit: vec![],
        })
    };
    sources(folder)?.into_iter().map(program).collect()
}

fn large_one(own: &Path, place: &str, settings: &Settings) -> Result<Program> {
    let text = large::write(own, &settings.large)?;
    Ok(Program {
        id: format!("{OWN}/large").into(),
        task: None,
        origin: Origin::Own,
        // It is made anew each time and lies nowhere in the project. This is what it is made of.
        file: format!("{place}/{OWN}"),
        url: None,
        edition: OWN_EDITION.to_string(),
        lines: lines(&text),
        text,
        shared: None,
        is_failing: false,
        unfit: vec![],
    })
}

/// The published programs in their folder, with what is known of them from trying them.
pub(crate) fn published(
    folder: &Path,
    place: &str,
    collection: &Collection,
    tasks: &[Task],
    tried: &Tried,
) -> Result<Vec<Program>> {
    let program = |listed: Listed| {
        let Listed { task, name, .. } = &listed;
        let edition = tried.edition.get(name);
        let edition = edition.with_context(|| format!("nobody has tried {name} yet. Run `benchmarks try`"))?;
        let text = listed.text()?;
        Ok(Program {
            id: name.clone().into(),
            task: Some(task.clone()),
            origin: Origin::Published,
            file: format!("{place}/{PUBLISHED}/{task}/{name}.rs"),
            url: Some(address(&collection.source, task, name)),
            edition: edition.clone(),
            lines: lines(&text),
            text,
            shared: None,
            is_failing: collection.failing.contains(name),
            unfit: tried.unfit.get(name).cloned().unwrap_or_default(),
        })
    };
    let listed = list(folder, tasks)?;
    let missing = tried.edition.keys().filter(|name| !listed.iter().any(|listed| listed.name == **name)).count();
    ensure!(missing == 0, "{missing} published programs are not here. Run `benchmarks import`");
    tables::all_there("failing", &collection.failing, listed.iter().map(|listed| &listed.name))?;
    listed.into_iter().map(program).collect()
}

/// A published program that was imported.
pub struct Listed {
    pub task: TaskId,
    pub name: String,
    file: PathBuf,
}

impl Listed {
    /// Its source.
    pub(crate) fn text(&self) -> Result<String> {
        files::text(&self.file)
    }
}

/// All published programs in the folder, in the order of their names.
pub fn list(folder: &Path, tasks: &[Task]) -> Result<Vec<Listed>> {
    let mut programs = vec![];
    for task in tasks.iter().filter(|task| folder.join(task.id.as_str()).is_dir()) {
        for file in sources(&folder.join(task.id.as_str()))? {
            programs.push(Listed { task: task.id.clone(), name: stem(&file)?, file });
        }
    }
    programs.sort_by(|a, b| a.name.cmp(&b.name));
    let twice = programs.windows(2).find(|pair| pair[0].name == pair[1].name);
    ensure!(twice.is_none(), "two published programs have the name {}", twice.expect("there is one")[0].name);
    Ok(programs)
}

/// Where a published program lies in its collection, at the commit that was taken.
fn address(source: &Source, task: &TaskId, name: &str) -> String {
    let path = format!("{}/blob/{}/Task/{task}/Rust/{name}.rs", source.url, source.commit);
    path.replace('+', "%2B").replace('#', "%23").replace('?', "%3F").replace(' ', "%20")
}

fn lines(text: &str) -> u64 {
    text.lines().count() as u64
}
