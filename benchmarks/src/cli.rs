//! The command line: which commands there are, what they take, and what they need to know.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};

use crate::crew::Crew;
use crate::git::Git;
use crate::ori::Ori;
use crate::programs::{OWN, PUBLISHED};
use crate::records::State;
use crate::run::{Wanted, run};
use crate::tables::{self, Tables};
use crate::tried::Tried;
use crate::{files, import, large, launch, programs, records, remote, report, trace, trying};

/// A command that a person can type.
struct Entry {
    name: &'static str,
    takes: &'static str,
    about: &'static str,
    /// The options that it knows. Each is followed by its value.
    options: &'static [&'static str],
    does: fn(&Given) -> Result<()>,
}

const COMMANDS: &[Entry] = &[
    Entry {
        name: "run",
        takes: "[<text>...]",
        about: "measure all programs that ori can build, or those of them with one of the texts in their name",
        options: &["commit", "ori", "toolchain", "on", "out"],
        does: measure,
    },
    Entry {
        name: "check",
        takes: "[<text>...]",
        about: "build and run all programs, or those with one of the texts in their name, and compare what they do",
        options: &["ori", "toolchain"],
        does: check,
    },
    Entry {
        name: "report",
        takes: "<file>",
        about: "how many times faster ori is than rustc, from the records of a run",
        options: &[],
        does: |given| {
            let [file] = given.words() else { bail!("this needs one file") };
            print!("{}", report_of(Path::new(file))?);
            Ok(())
        },
    },
    Entry {
        name: "large",
        takes: "<file>",
        about: "write the large program that is made of our own ones",
        options: &[],
        does: |given| {
            let [file] = given.words() else { bail!("this needs one file") };
            let text = large::write(&given.folder.join(OWN), &Tables::read(&given.folder)?.settings.large)?;
            std::fs::write(file, text).with_context(|| format!("cannot write {file}"))
        },
    },
    Entry {
        name: "import",
        takes: "",
        about: "fetch the tasks and the published programs, and try each of these with rustc",
        options: &["toolchain"],
        does: |given| {
            let settings = Tables::read(&given.folder)?.settings;
            let imported = import::import(&settings.source, &given.folder, &given.scratch("import"))?;
            println!("{} tasks and {} programs", imported.tasks, imported.programs);
            try_published(given)
        },
    },
    Entry {
        name: "try",
        takes: "",
        about: "find out with rustc which edition each published program needs, and why some cannot be compared",
        options: &["toolchain"],
        does: try_published,
    },
];

/// What was typed, and where.
struct Given {
    /// The folder of this crate.
    folder: PathBuf,
    /// The project that it lies in.
    root: PathBuf,
    words: Vec<String>,
    options: BTreeMap<String, String>,
}

/// Runs what was typed.
pub fn main(args: Vec<OsString>) -> Result<()> {
    // These two are how this program starts itself.
    if let [word, rest @ ..] = args.as_slice() {
        if word == "launch" {
            let [order, program @ ..] = rest else { bail!("the launcher needs an order") };
            return launch::obey(&order.to_string_lossy(), program);
        }
        if word == trace::WATCHED {
            return trace::become_watched(rest).map(|never| match never {});
        }
    }
    let args = args.into_iter().map(|arg| arg.into_string().ok().context("this is no readable text"));
    let args = args.collect::<Result<Vec<String>>>()?;
    let Some(entry) = args.first().and_then(|name| COMMANDS.iter().find(|entry| entry.name == name)) else {
        print!("{}", help());
        ensure!(args.is_empty() || args[0] == "help" || args[0] == "--help", "there is no command {}", args[0]);
        return Ok(());
    };
    let (words, options) = parse(&args[1..], entry.options)?;
    let folder = find_folder()?;
    let root = folder.parent().context("this crate lies in a project")?.to_path_buf();
    clear_leftovers(&root.join(LOCAL))?;
    (entry.does)(&Given { folder, root, words, options })
}

/// Where a project keeps what nobody else needs.
const LOCAL: &str = ".local";
/// How the folders begin that this program makes there. What follows is what for, and which process made it.
const OURS: &str = "benchmarks-";

/// Removes what earlier runs could not clear away, because something ended them.
fn clear_leftovers(folder: &Path) -> Result<()> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Ok(());
    };
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let maker = name
            .strip_prefix(OURS)
            .and_then(|rest| rest.rsplit_once('-'))
            .and_then(|(_, maker)| maker.parse::<u32>().ok());
        if maker.is_some_and(|maker| !Path::new("/proc").join(maker.to_string()).exists()) {
            files::remove(&entry.path())?;
        }
    }
    Ok(())
}

fn help() -> String {
    let line = |entry: &Entry| {
        let options: String = entry.options.iter().map(|option| format!(" [--{option} <value>]")).collect();
        format!("  {:<10}{}{options}\n            {}\n", entry.name, entry.takes, entry.about)
    };
    let commands: String = COMMANDS.iter().map(line).collect();
    format!("benchmarks: measures ori against rustc on the tasks of Rosetta Code\n\n{commands}")
}

/// Tells options from words.
fn parse(args: &[String], known: &[&str]) -> Result<(Vec<String>, BTreeMap<String, String>)> {
    let (mut words, mut options) = (vec![], BTreeMap::new());
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.strip_prefix("--") {
            Some(name) => {
                ensure!(known.contains(&name), "there is no option --{name} here");
                let value = args.next().with_context(|| format!("--{name} needs a value"))?;
                options.insert(name.to_string(), value.clone());
            }
            None => words.push(arg.clone()),
        }
    }
    Ok((words, options))
}

/// The folder with the tables: the one this is called in, or the one of this crate below it.
fn find_folder() -> Result<PathBuf> {
    let here = std::env::current_dir().context("cannot tell which folder this is")?;
    let mut places = [here.clone(), here.join("benchmarks")].into_iter();
    let found = places.find(|folder| folder.join("metrics.toml").is_file());
    found.context("call this in the project, or in its folder benchmarks")
}

impl Given {
    fn words(&self) -> &[String] {
        &self.words
    }

    fn option(&self, name: &str) -> Option<&str> {
        self.options.get(name).map(String::as_str)
    }

    /// The name of this crate's folder in the project.
    fn place(&self) -> Result<String> {
        Ok(self.folder.file_name().context("a folder has a name")?.to_string_lossy().into_owned())
    }

    /// A folder for what is needed only for a moment. Its name always has the same length, because programs hold the path
    /// of their source and would be larger or smaller by that.
    fn scratch(&self, name: &str) -> PathBuf {
        self.root.join(LOCAL).join(format!("{OURS}{name}-{:010}", std::process::id()))
    }

    /// The folder of the pinned Rust release.
    fn toolchain(&self) -> Result<PathBuf> {
        if let Some(folder) = self.option("toolchain") {
            return Ok(absolute(folder)?);
        }
        let output = Command::new("rustc").args(["--print", "sysroot"]).current_dir(&self.root).output();
        let output = output.context("cannot start rustc to ask where it lies")?;
        ensure!(
            output.status.success(),
            "rustc does not say where it lies: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
        Ok(PathBuf::from(String::from_utf8_lossy(&output.stdout).trim()))
    }
}

fn absolute(path: &str) -> std::io::Result<PathBuf> {
    std::path::absolute(path)
}

/// Measures an ori, here or on another machine, and writes the records.
fn measure(given: &Given) -> Result<()> {
    let settings = Tables::read(&given.folder)?.settings;
    let out = given
        .option("out")
        .map(absolute)
        .transpose()?
        .unwrap_or_else(|| given.root.join(LOCAL).join("benchmarks.jsonl"));
    let (commit, ori) = ori(given)?;
    let wanted = Wanted {
        folder: given.folder.clone(),
        place: given.place()?,
        launcher: std::env::current_exe()?,
        toolchain: given.toolchain()?,
        ori,
        commit,
        only: given.words.clone(),
        scratch: given.scratch("run"),
        lock: runtime_folder().join("measuring.lock"),
        out: out.clone(),
    };
    // Better now than after hours of measuring.
    std::fs::write(&out, "").with_context(|| format!("cannot write {}", out.display()))?;
    let say = &mut |line: &str| eprintln!("{line}");
    let failed = match given.option("on") {
        Some(host) => remote::run(host, &settings.elsewhere.folder, &wanted, say),
        None => run(&wanted, say).and_then(|ran| {
            ensure!(ran.failed.is_empty(), "nothing is known about these:\n{}", ran.failed.join("\n"));
            Ok(())
        }),
    };
    // Even a run in which something went wrong may have measured the rest.
    if std::fs::metadata(&out)?.len() > 0 {
        print!("{}\nThe records are in {}\n", report_of(&out)?, out.display());
    }
    failed
}

/// Where the programs of one person keep what others of them look for, such as locks. A session without a desktop does
/// not name it.
fn runtime_folder() -> PathBuf {
    let usual = || Path::new("/run/user").join(rustix::process::getuid().to_string());
    std::env::var_os("XDG_RUNTIME_DIR").map_or_else(usual, PathBuf::from)
}

/// Which programs do the same as under rustc. Nothing is measured, so it does not matter how the ori was built.
fn check(given: &Given) -> Result<()> {
    let tables = Tables::read(&given.folder)?;
    let tasks = tables::tasks(&given.folder.join(import::TASKS))?;
    let tried = Tried::read(&given.folder.join(PUBLISHED))?;
    let mut programs = programs::all(&given.folder, &given.place()?, &tables.settings, &tasks, &tried)?;
    programs::choose(&mut programs, &given.words)?;
    let scratch = given.scratch("check");
    files::empty(&scratch)?;
    // Others may build a new one meanwhile.
    let ori = given.option("ori").map_or_else(|| Ok(given.root.join("compiler/target/debug/ori")), absolute)?;
    let aside = scratch.join("ori");
    Ori::Given(ori).put(&aside, &scratch, &mut |_| {})?;
    let crew = Crew::new(&tables, &std::env::current_exe()?, &given.toolchain()?, &aside, &scratch.join("crew"))?;
    tried.holds_for(&crew.any().rustc()?)?;
    let states = crew.each(&programs, |bench, program| bench.check(program))?;
    files::remove(&scratch)?;
    let mut counts = BTreeMap::new();
    for (program, (state, reasons)) in programs.iter().zip(&states) {
        *counts.entry(*state).or_insert(0) += 1;
        println!("{:<13} {:<60} {}", state.to_string(), program.id, reasons.join(", "));
    }
    println!();
    counts.iter().for_each(|(state, count)| println!("{count:>5} {state}"));
    ensure!(!counts.contains_key(&State::Differs), "ori is wrong about the programs that differ");
    Ok(())
}

/// Which ori is measured, and the commit that it is built from.
fn ori(given: &Given) -> Result<(String, Ori)> {
    let commit = given.option("commit");
    let Some(ori) = given.option("ori").map(absolute).transpose()? else {
        let commit = Git::at(&given.root).commit(commit.unwrap_or("HEAD"))?;
        let kept = given.root.join(LOCAL).join(format!("{OURS}ori"));
        return Ok((commit.clone(), Ori::Commit { root: given.root.clone(), commit, kept }));
    };
    let is_debug = ori.components().any(|part| part.as_os_str() == "debug");
    ensure!(!is_debug, "{} is a debug build, and its times would say nothing", ori.display());
    let commit = commit.context("say with --commit which commit this ori was built from")?;
    // On another machine there is only what a run needs, and the name comes from the one that asked for it.
    let is_known = given.root.join(".git").exists();
    Ok((if is_known { Git::at(&given.root).commit(commit)? } else { commit.to_string() }, Ori::Given(ori)))
}

fn report_of(file: &Path) -> Result<String> {
    let text = std::fs::read_to_string(file).with_context(|| format!("cannot read {}", file.display()))?;
    let records = records::from_lines(&text).with_context(|| format!("{} holds no records", file.display()))?;
    Ok(report::report(&records))
}

/// Writes the table of what is known of the published programs. Only rustc has a part in it.
fn try_published(given: &Given) -> Result<()> {
    let tables = Tables::read(&given.folder)?;
    let tasks = tables::tasks(&given.folder.join(import::TASKS))?;
    let published = given.folder.join(PUBLISHED);
    let scratch = given.scratch("try");
    let crew = Crew::new(&tables, &std::env::current_exe()?, &given.toolchain()?, Path::new("ori"), &scratch)?;
    let tried = trying::find(&crew, &published, &given.place()?, &tables.settings.source, &tasks)?;
    tried.write(&published)?;
    println!("tried {} programs, and {} of them cannot be compared", tried.edition.len(), tried.unfit.len());
    files::remove(&scratch)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn options_are_told_from_words() {
        let (rest, options) = parse(&words("abc --out x.jsonl own/ --commit HEAD"), &["out", "commit"]).unwrap();
        assert_eq!(rest, ["abc", "own/"]);
        assert_eq!(
            options,
            [("out", "x.jsonl"), ("commit", "HEAD")].map(|(a, b)| (a.to_string(), b.to_string())).into()
        );
        assert!(parse(&words("--luck 1"), &["out"]).is_err() && parse(&words("--out"), &["out"]).is_err());
    }

    #[test]
    fn a_debug_build_is_never_measured() {
        let given = |ori: &str| {
            let options = [("ori", ori), ("commit", "x")].map(|(a, b)| (a.to_string(), b.to_string())).into();
            Given { folder: "/none/benchmarks".into(), root: "/none".into(), words: vec![], options }
        };
        assert!(ori(&given("/x/target/debug/ori")).is_err());
        let (commit, ori) = ori(&given("/x/target/release/ori")).unwrap();
        assert!(commit == "x" && matches!(ori, Ori::Given(file) if file == Path::new("/x/target/release/ori")));
    }

    #[test]
    fn only_what_a_dead_run_left_behind_is_cleared() {
        let project = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let folder = project.join(LOCAL).join("benchmarks-tests").join(format!("leftovers-{}", std::process::id()));
        // No process can have a number as large as the first one.
        let dead = format!("{OURS}run-{}", u32::MAX);
        let given = Given { folder: folder.clone(), root: folder.clone(), words: vec![], options: BTreeMap::new() };
        let alive = given.scratch("run").file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(alive.len(), dead.len());
        let others = [alive, format!("{OURS}tests"), "papers-4294967295".to_string()];
        for name in others.iter().chain([&dead]) {
            files::empty(&folder.join(name)).unwrap();
        }
        clear_leftovers(&folder).unwrap();
        assert!(!folder.join(dead).exists() && others.iter().all(|name| folder.join(name).is_dir()));
        files::remove(&folder).unwrap();
    }
}
