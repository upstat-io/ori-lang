//! Imports from a small collection, tries what was imported, and builds the large program.

use std::collections::BTreeMap;
use std::path::Path;

use benchmarks::crew::Crew;
use benchmarks::git::Git;
use benchmarks::import::{Imported, import};
use benchmarks::ori::Ori;
use benchmarks::records::{Source, State};
use benchmarks::tables::{Collection, Large, Tables};
use benchmarks::tried::Tried;
use benchmarks::{files, programs, tables, trying};

use crate::place::{FAITHFUL, Project, RUNNER, Scratch, git, program, rustc, toolchain};

/// A program that says when it was built. So it does the same however often it runs, until it is built again.
const AGE: &str = "fn main() { println!(\"{:?}\", std::fs::metadata(\"/program\").unwrap().modified()) }\n";

/// A collection with one commit after the pinned one, and how to get at it.
fn collection(scratch: &Scratch) -> Collection {
    let files = [
        ("Task/A+B/00-META.yaml", "---\nfrom: http://rosettacode.org/wiki/A+B\n"),
        ("Task/A+B/00-TASK.txt", "Add two numbers.\n"),
        ("Task/A+B/Rust/a+b-1.rs", "fn main() { let dyn = 3; println!(\"{}\", dyn) }\n"),
        ("Task/A+B/Rust/a+b-2.rs", "async fn x() {}\nfn main() { let _ = x(); }\n"),
        ("Task/A+B/C/a+b.c", "int main() { return 0; }\n"),
        ("Task/Echo/00-META.yaml", "---\nfrom: http://rosettacode.org/wiki/Echo\n"),
        ("Task/Echo/Rust/echo-1.rs", "fn main() { let dyn = 3; let x: u8 = \"\"; let y: u8 = \"\"; }\n"),
        ("Task/Echo/Rust/echo-2.rs", AGE),
        ("Task/Foxes/00-META.yaml", "---\nfrom: http://rosettacode.org/wiki/Foxes\n"),
        ("Task/Foxes/Rust/foxes.rs", "fn main() {}\n"),
    ];
    for (name, text) in files {
        scratch.file(&format!("collection/{name}"), text);
    }
    let folder = scratch.path.join("collection");
    git(&folder, &["init", "--quiet", "--initial-branch=main"]);
    // As the server that the real one lies on.
    git(&folder, &["config", "uploadpack.allowFilter", "true"]);
    git(&folder, &["config", "uploadpack.allowAnySHA1InWant", "true"]);
    git(&folder, &["add", "--all"]);
    git(&folder, &["commit", "--quiet", "--message=one"]);
    let commit = Git::at(&folder).commit("HEAD").unwrap();
    scratch.file("collection/Task/A+B/Rust/a+b-3.rs", "too new\n");
    git(&folder, &["add", "--all"]);
    git(&folder, &["commit", "--quiet", "--message=two"]);
    let source =
        Source { name: "Tasks".into(), url: format!("file://{}", folder.display()), commit, license: "none".into() };
    let (language, editions, failing) = ("Rust".into(), vec!["2024".into(), "2015".into()], [].into());
    Collection { source, first: 'A', last: 'E', language, editions, failing }
}

#[test]
fn the_wanted_programs_of_the_pinned_commit_are_imported_and_tried() {
    let project = Project::new("import", "", str::to_string);
    let scratch = &project.scratch;
    let folder = scratch.path.join("benchmarks");
    scratch.file("benchmarks/published/LICENSE", "terms\n");
    scratch.file("benchmarks/published/Old-task/old.rs", "fn main() {}\n");
    let collection = collection(scratch);
    let imported = import(&collection, &folder, &scratch.path.join("clone")).unwrap();
    assert_eq!(imported, Imported { tasks: 2, programs: 4 });
    assert!(!scratch.path.join("clone").exists());

    let tasks = tables::tasks(&folder.join("tasks.toml")).unwrap();
    assert_eq!(tasks.iter().map(|task| task.id.as_str()).collect::<Vec<_>>(), ["A+B", "Echo"]);
    let published = folder.join("published");
    let listed = programs::list(&published, &tasks).unwrap();
    let names: Vec<_> = listed.iter().map(|program| program.name.as_str()).collect();
    assert_eq!(names, ["a+b-1", "a+b-2", "echo-1", "echo-2"]);
    // What stands beside the programs belongs to whoever put it there, and an older import is gone.
    assert!(published.join("LICENSE").is_file() && !published.join("Old-task").exists());

    let work = scratch.path.join("work");
    let crew = Crew::new(&project.tables, Path::new(RUNNER), &toolchain(), &project.ori, &work).unwrap();
    trying::find(&crew, &published, "benchmarks", &collection, &tasks).unwrap().write(&published).unwrap();
    let Tried { rustc: with, edition, unfit } = Tried::read(&published).unwrap();
    assert_eq!(with, rustc());
    // The first one uses a name that later editions have taken, the second one needs a later edition, and the third one
    // builds with none, but has fewer errors with the old one.
    let pairs = |of: &[(&str, &str)]| of.iter().map(|(name, said)| (name.to_string(), said.to_string())).collect();
    let editions: BTreeMap<_, _> =
        pairs(&[("a+b-1", "2015"), ("a+b-2", "2024"), ("echo-1", "2015"), ("echo-2", "2024")]);
    assert_eq!(edition, editions);
    // One round would not tell that the last one is not always the same.
    let reasons = unfit.into_iter().map(|(name, reasons)| (name, reasons.join(", ")));
    let changes = "it does something else each time it runs";
    assert_eq!(reasons.collect::<BTreeMap<_, _>>(), pairs(&[("echo-1", "mismatched types"), ("echo-2", changes)]));
}

/// Every program of ours has to fit into the large one, whoever adds it. Here each is there only once.
#[test]
fn the_large_program_holds_all_of_ours_and_runs() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut settings = Tables::read(folder).unwrap().settings.large;
    settings.lines = 1;
    let text = benchmarks::large::write(&folder.join("own"), &settings).unwrap();
    // Each is a module with a number in front of its name.
    let modules =
        text.lines().filter_map(|line| line.strip_prefix("mod p")?.strip_suffix("_copy_0 {")?.split_once('_'));
    let modules: Vec<&str> = modules.map(|(_, name)| name).collect();
    let ours = files::sources(&folder.join("own")).unwrap();
    let ours: Vec<_> = ours.iter().map(|file| files::stem(file).unwrap().replace(['-', '.'], "_")).collect();
    assert!(modules == ours && ours.len() > 100, "{modules:?}");
    let project = Project::new("large", FAITHFUL, |settings| {
        settings.replace("processor_seconds = 1\n", "processor_seconds = 20\n")
    });
    let (state, missing) = project.bench().check(&program(&text)).unwrap();
    assert_eq!((state, missing), (State::Possible, vec![]));
}

/// In a second copy of a program, every number is another one, and none of it runs.
#[test]
fn the_large_program_grows_by_copies_that_are_not_alike() {
    let project = Project::new("copies", FAITHFUL, str::to_string);
    let own = "#![no_std]\n#![no_main]\n\nmod shared;\n\nfn three(n: u64) -> u64 {\n    n + 3\n}\n\n#[unsafe(no_mangle)]\nextern \"C\" fn main() -> i32 {\n    shared::number(three(4));\n    0\n}\n";
    project.scratch.file("own/one.rs", own);
    project.scratch.file("own/two.rs", &own.replace("n + 3", "n + 5"));
    for name in ["mod.rs", "numbers.rs"] {
        let shared = Path::new(env!("CARGO_MANIFEST_DIR")).join("own/shared").join(name);
        project.scratch.file(&format!("own/shared/{name}"), &std::fs::read_to_string(shared).unwrap());
    }
    let folder = project.scratch.path.join("own");
    let with = |names: &[&str]| {
        let settings = Large { lines: 400, only_built: names.iter().map(|name| name.to_string()).collect() };
        benchmarks::large::write(&folder, &settings)
    };
    let refused = "no program has these names, which the settings list as only_built: tow, zebra";
    assert_eq!(with(&["zebra", "two", "tow"]).unwrap_err().to_string(), refused);
    let text = with(&["two"]).unwrap();
    // The last copy is whole, and what starts all of them comes after it.
    let lines = text.lines().count();
    assert!((400..500).contains(&lines), "{lines}");
    let adds: Vec<&str> = text.lines().filter_map(|line| line.strip_prefix("    n + ")).collect();
    assert!(adds.starts_with(&["3", "5", "4", "6", "5", "7"]), "{adds:?}");
    // Only the first program runs, and only its first copy: 4 + 3.
    let says_seven = "with 's/shared::number(three(4))/shared::number(7)/; s/n + [0-9]*/n/'";
    let project = Project::new("copies-run", says_seven, str::to_string);
    assert_eq!(project.bench().check(&program(&text)).unwrap(), (State::Possible, vec![]));
}

/// The project may have changed since, or be in the middle of a change. How ori is built is for each commit to say.
#[test]
fn an_ori_is_built_from_the_commit_and_not_from_what_lies_there() {
    let scratch = Scratch::new("ori");
    let root = scratch.path.join("project");
    let commit = || {
        git(&root, &["add", "--all"]);
        git(&root, &["commit", "--quiet", "--message", "a change"]);
        Git::at(&root).commit("HEAD").unwrap()
    };
    // Its builder writes some words in the place of an ori, and then ends with this status.
    let builder = |words: &str, status: u8| {
        let write = format!("std::fs::write(std::env::args().nth(1).unwrap(), \"{words}\").unwrap();");
        let text = format!("fn main() {{\n    {write}\n    std::process::exit({status})\n}}\n");
        scratch.file("project/compiler/ori_dist/src/main.rs", &text);
    };
    let package = "name = \"ori_dist\"\nversion = \"0.1.0\"\n";
    scratch.file("project/rust-toolchain.toml", include_str!("../../../rust-toolchain.toml"));
    scratch.file("project/compiler/Cargo.toml", "[workspace]\nresolver = \"2\"\nmembers = [\"ori_*\"]\n");
    scratch.file("project/compiler/Cargo.lock", &format!("version = 4\n\n[[package]]\n{package}"));
    git(&root, &["init", "--quiet", "--initial-branch=main"]);
    let too_old = commit();
    scratch.file("project/compiler/ori_dist/Cargo.toml", &format!("[package]\n{package}edition = \"2024\"\n"));
    let [first, second, failing] = [("first", 0), ("second", 0), ("failing", 1)].map(|(words, status)| {
        builder(words, status);
        commit()
    });
    builder("unfinished", 0);

    let kept = scratch.path.join("kept");
    let put = |commit: &str| {
        let ori = Ori::Commit { root: root.clone(), commit: commit.to_string(), kept: kept.clone() };
        let (file, mut builds) = (scratch.path.join("put"), 0);
        ori.put(&file, &scratch.path.join("work"), &mut |_| builds += 1)?;
        anyhow::Ok((builds, std::fs::read_to_string(file)?))
    };
    assert_eq!(put(&first).unwrap(), (1, "first".to_string()));
    assert_eq!(put(&first).unwrap(), (0, "first".to_string()));
    assert_eq!(put(&second).unwrap(), (1, "second".to_string()));
    // One is kept and no more.
    let names: Vec<_> = std::fs::read_dir(&kept).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    assert_eq!(names, [second.as_str()]);
    assert!(!scratch.path.join("work").exists());
    // What a build has left that failed in the end is not taken the next time either.
    let refused = [(&too_old, "does not say how"), (&failing, "cannot be built"), (&failing, "cannot be built")];
    for (commit, because) in refused {
        let error = put(commit).unwrap_err().to_string();
        assert!(error.contains(because), "{error}");
    }
}
