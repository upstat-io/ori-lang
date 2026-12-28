//! What a compiler learns from: crates made of the programs in a folder.
//!
//! The folder has one folder for each kind of crate. Every program in it is a crate by itself, and all of one kind are
//! another one together, each of them many times. So there are small crates, where starting takes most of the time, and
//! large ones, where it does not count.
//!
//! A program is the inside of a module with a function `main`. One that the compiler refuses teaches it something as well,
//! as long as the front end has seen all of it by then.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail, ensure};

use crate::recipe::Recipe;
use crate::{counts, files};

struct Kind {
    /// Where its programs lie.
    folder: &'static str,
    /// What a crate of this kind starts with. It calls `run`, which calls the programs.
    head: &'static str,
    /// How often the large crate has each program.
    copies: usize,
}

const KINDS: [Kind; 2] = [
    Kind { folder: "whole", head: "fn main() {\n    run();\n}\n", copies: 12 },
    Kind { folder: "numbers", head: WITHOUT_STD, copies: 380 },
];

const WITHOUT_STD: &str = "#![no_std]
#![no_main]

#[link(name = \"c\")]
unsafe extern \"C\" {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[unsafe(no_mangle)]
extern \"C\" fn main() -> i32 {
    run();
    0
}
";

/// The crates of a training, as files in a folder.
pub struct Crates {
    folder: PathBuf,
    names: Vec<String>,
}

/// What a compiler made of a crate.
#[derive(PartialEq, Eq)]
struct Outcome {
    /// Which crate, and how the compiler was called for it.
    of: String,
    said: String,
    /// Nothing if it refused the crate.
    written: Option<Vec<u8>>,
}

/// What a compiler made of all crates.
pub struct Outcomes(Vec<Outcome>);

impl Crates {
    /// Makes them of the programs in a folder.
    pub fn write(training: &Path, folder: &Path) -> Result<Crates> {
        files::empty(folder)?;
        let mut names = vec![];
        for (name, text) in crates(training)? {
            let file = folder.join(&name);
            std::fs::write(&file, text).with_context(|| format!("cannot write {}", file.display()))?;
            names.push(name);
        }
        Ok(Crates { folder: folder.to_path_buf(), names })
    }

    /// Has a compiler build each of them in every way that the recipe names. If it counts, that goes into the folder.
    pub fn build(&self, compiler: &Path, recipe: &Recipe, counted: Option<&Path>) -> Result<Outcomes> {
        let mut outcomes = vec![];
        for name in &self.names {
            for way in &recipe.ways {
                let mut command = Command::new(compiler);
                command.args(&recipe.arguments).args(way).args(["-o", WRITTEN, name]);
                if let Some(folder) = counted {
                    counts::collect(&mut command, folder);
                }
                outcomes.push(self.outcome(command, name, way)?);
            }
        }
        Ok(Outcomes(outcomes))
    }

    fn outcome(&self, mut command: Command, name: &str, way: &[String]) -> Result<Outcome> {
        let of = format!("{name} with {way:?}");
        command.env("RUSTC_BOOTSTRAP", "1").current_dir(&self.folder).stdin(Stdio::null());
        let output = command.output().context("cannot start the compiler")?;
        let said = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
        let file = self.folder.join(WRITTEN);
        let written = match output.status.code() {
            Some(0) => {
                let written = std::fs::read(&file).with_context(|| format!("nothing was written for {of}"))?;
                std::fs::remove_file(&file).with_context(|| format!("cannot delete {}", file.display()))?;
                Some(written)
            }
            Some(1) if is_not_supported(&said, name) => None,
            _ => bail!("the compiler has failed at {of}: {}\n{said}", output.status),
        };
        Ok(Outcome { of, said: said.into_owned(), written })
    }
}

/// What a compiler is told to call the program that it writes.
const WRITTEN: &str = "written";

/// Whether ori has refused a crate because of something in it, whose place it then names. If it refuses an option, it has
/// not seen the crate, and nobody would notice that it has learned nothing.
fn is_not_supported(said: &str, name: &str) -> bool {
    let place = format!("--> {name}:");
    let lines = || said.lines().map(str::trim_start);
    lines()
        .zip(lines().skip(1))
        .any(|(what, at)| what.starts_with("error: ori does not support ") && at.starts_with(&place))
}

impl Outcomes {
    /// How often a compiler was called for them.
    pub fn count(&self) -> usize {
        self.0.len()
    }

    /// Fails if two compilers did not make the same of all crates.
    pub fn same_as(&self, other: &Outcomes) -> Result<()> {
        for (one, other) in self.0.iter().zip(&other.0) {
            ensure!(one == other, "the program does not do the same when it is built by what was counted: {}", one.of);
        }
        Ok(())
    }
}

/// The names of all crates, and their texts.
fn crates(training: &Path) -> Result<Vec<(String, String)>> {
    let mut crates = vec![];
    for kind in &KINDS {
        let programs = programs(&training.join(kind.folder))?;
        for program in &programs {
            crates.push((
                format!("{}-{}.rs", kind.folder, program.name),
                kind.crate_of(std::slice::from_ref(program), 1),
            ));
        }
        crates.push((format!("{}.rs", kind.folder), kind.crate_of(&programs, kind.copies)));
    }
    Ok(crates)
}

struct Program {
    name: String,
    text: String,
}

/// The programs in a folder, by their names, so that the crates are the same on every machine.
fn programs(folder: &Path) -> Result<Vec<Program>> {
    let cannot = || format!("cannot read the programs in {}", folder.display());
    let mut programs = vec![];
    for entry in std::fs::read_dir(folder).with_context(cannot)? {
        let file = entry.with_context(cannot)?.path();
        let name = file.file_stem().and_then(|name| name.to_str()).with_context(cannot)?.to_string();
        programs.push(Program { name, text: std::fs::read_to_string(&file).with_context(cannot)? });
    }
    ensure!(!programs.is_empty(), "there are no programs in {}", folder.display());
    programs.sort_by(|one, other| one.name.cmp(&other.name));
    Ok(programs)
}

impl Kind {
    fn crate_of(&self, programs: &[Program], copies: usize) -> String {
        let (mut modules, mut calls) = (String::new(), String::new());
        for copy in 0..copies {
            for Program { name, text } in programs {
                modules += &format!("\nmod {name}_{copy} {{\n{text}}}\n");
                calls += &format!("    {name}_{copy}::main();\n");
            }
        }
        format!("{}{modules}\nfn run() {{\n{calls}}}\n", self.head)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_come_in_the_order_of_their_names() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.local/compiler-tests/dist/order");
        files::empty(&folder).unwrap();
        let names = ["c", "a", "d", "b"];
        for name in names {
            std::fs::write(folder.join(name).with_extension("rs"), name).unwrap();
        }
        let programs = programs(&folder).unwrap();
        files::remove(&folder).unwrap();
        let read: Vec<String> = programs.into_iter().map(|program| program.name + &program.text).collect();
        assert_eq!(read, ["aa", "bb", "cc", "dd"]);
    }
}
