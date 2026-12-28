//! What is proven, looked at with nothing but Lean's own means.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

use crate::lean::{ask, built, folder, run};

/// The program that the tests ask what the definitions give, and the function in it that answers.
const ASKED: (&str, &str) = ("Answers", "Answers.answerTo");

/// What Lean has of a constant.
struct Constant {
    module: String,
    name: String,
    is_theorem: bool,
    axioms: BTreeSet<String>,
    unsafe_axioms: BTreeSet<String>,
    /// Whether it is a definition that stands for code of the compiler.
    is_about: bool,
    /// Whether it has a part in what the definitions are asked.
    is_asked: bool,
    /// Whether something else runs in its place than what the theorems see.
    is_replaced: bool,
}

impl Constant {
    fn read(line: &str) -> Constant {
        let [module, name, kind, safe, not_safe, about, asked, replaced] = line.split('\t').collect::<Vec<_>>()[..]
        else {
            panic!("{line}")
        };
        let words = |words: &str| words.split_whitespace().map(String::from).collect();
        Constant {
            module: module.into(),
            name: name.into(),
            is_theorem: kind == "theorem",
            axioms: words(safe),
            unsafe_axioms: words(not_safe),
            is_about: about == "about",
            is_asked: asked == "asked",
            is_replaced: replaced == "replaced",
        }
    }

    /// Whether it belongs to what is stated and proven, and not to the program beside that.
    fn is_theory(&self) -> bool {
        self.module.starts_with("Ori.")
    }
}

/// Everything that is defined and proven, and the program that is asked about it.
static OWN: LazyLock<Vec<Constant>> = LazyLock::new(|| {
    built(&[]);
    let (program, function) = ASKED;
    let mut modules = modules_in(&folder().join("Ori"), "Ori");
    modules.push(program.into());
    let words: Vec<&str> = [function].into_iter().chain(modules.iter().map(String::as_str)).collect();
    let own: Vec<Constant> = run("listed", &words, "").lines().map(Constant::read).collect();
    let is_there = |module: &&String| own.iter().any(|constant| constant.module == **module);
    let empty: Vec<&String> = modules.iter().filter(|module| !is_there(module)).collect();
    assert!(empty.is_empty(), "nothing was read of {empty:?}");
    own
});

/// The modules of all files in Lean below a folder. `name` is what the folder is called in their names.
fn modules_in(folder: &Path, name: &str) -> Vec<String> {
    let mut modules = vec![];
    for path in std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()) {
        let name = format!("{name}.{}", path.file_stem().unwrap().to_str().unwrap());
        if path.is_dir() {
            modules.extend(modules_in(&path, &name));
        } else if path.extension().is_some_and(|extension| extension == "lean") {
            modules.push(name);
        }
    }
    modules.sort();
    modules
}

fn names<'a>(constants: impl Iterator<Item = &'a Constant>) -> Vec<&'a str> {
    constants.map(|constant| &*constant.name).collect()
}

#[test]
fn nothing_is_open_and_no_axiom_was_added() {
    // These three belong to Lean's logic. An open proof comes down to another one, and so does one that has only run.
    let standard = ["Classical.choice", "Quot.sound", "propext"].map(String::from).into();
    let more = OWN.iter().filter(|constant| !constant.axioms.is_subset(&standard));
    assert_eq!(names(more), Vec::<&str>::new());
    // Only the program beside it can have to do with something unsafe.
    let not_safe = OWN.iter().filter(|constant| constant.is_theory() && !constant.unsafe_axioms.is_empty());
    assert_eq!(names(not_safe), Vec::<&str>::new());
    let theorems = OWN.iter().filter(|constant| constant.is_theory() && constant.is_theorem).count();
    assert!(theorems > 100, "only {theorems} theorems were read");
}

/// Proofs say something about the compiler only as far as their definitions do what its code does.
#[test]
fn every_definition_about_the_compiler_is_compared_with_it() {
    let (seen, unseen): (Vec<&Constant>, Vec<&Constant>) =
        OWN.iter().filter(|constant| constant.is_about).partition(|constant| constant.is_asked);
    assert_eq!(names(unseen.into_iter()), Vec::<&str>::new(), "nobody asks what these give");
    assert!(seen.len() > 20, "only {} were read", seen.len());
}

/// The comparison runs the definitions, and the theorems speak of what stands in them. If Lean ran something else in place of
/// one, both could go well and say nothing about each other.
#[test]
fn what_is_compared_is_what_the_theorems_are_about() {
    let replaced = OWN.iter().filter(|constant| constant.is_theory() && constant.is_asked && constant.is_replaced);
    assert_eq!(names(replaced), Vec::<&str>::new());
}

/// Tactics and macros could put something into Lean that its kernel has never seen. This gives the kernel everything again,
/// without any of them.
#[test]
fn the_kernel_alone_accepts_everything_again() {
    built(&["Ori"]);
    ask(&["env", "leanchecker", "Ori"], "");
}
