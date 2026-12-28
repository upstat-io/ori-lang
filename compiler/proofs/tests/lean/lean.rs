//! Asks Lean about the proofs beside this crate.

use std::env::{split_paths, var_os};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};

/// The folder of this crate, where the proofs are as well.
pub fn folder() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// Lean's build tool. Its toolchain manager puts that into a folder of its own, where not everybody looks for programs.
fn lake() -> PathBuf {
    let in_path = var_os("PATH").into_iter().flat_map(|path| split_paths(&path).collect::<Vec<_>>());
    let home = var_os("HOME").map(|home| PathBuf::from(home).join(".elan"));
    let managed = var_os("ELAN_HOME").map(PathBuf::from).or(home).map(|elan| elan.join("bin"));
    let found = in_path.chain(managed).map(|folder| folder.join("lake")).find(|file| file.is_file());
    found.unwrap_or_else(|| {
        panic!(
            "Lean is not installed, so nothing here was compared with what is proven. \
             Install elan (https://github.com/leanprover/elan) and run the tests again. \
             It fetches the version of Lean that {} names",
            folder().join("lean-toolchain").display()
        )
    })
}

/// Each process of Lean can take more than a gigabyte of memory, so only one test at a time asks for something, and Lake
/// runs no more than two of them at once.
static TURN: Mutex<()> = Mutex::new(());
const LIMIT: (&str, &str) = ("LEAN_NUM_THREADS", "2");

/// Asks something of Lake and gives what it writes. `input` is what the program reads.
pub fn ask(arguments: &[&str], input: &str) -> String {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let mut command = Command::new(lake());
    command.args(arguments).current_dir(folder()).envs([LIMIT]);
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let mut given = child.stdin.take().unwrap();
    // It answers while it is still asked, so somebody has to listen at the same time. If it ends before it has read
    // everything, its own words below say more than the error here.
    let output = std::thread::scope(|scope| {
        scope.spawn(move || given.write_all(input.as_bytes()).ok());
        child.wait_with_output().unwrap()
    });
    let (said, complained) = (String::from_utf8(output.stdout).unwrap(), String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "lake {arguments:?} failed:\n{said}\n{complained}");
    said
}

/// Has something built, or without a name everything there is. Whoever else wants that at the same time waits.
pub fn built(targets: &[&str]) {
    std::fs::create_dir_all(folder().join(".lake")).unwrap();
    let turn = File::create(folder().join(".lake/turn")).unwrap();
    turn.lock().unwrap();
    ask(&[&["build"], targets].concat(), "");
}

/// Runs one of the programs in Lean that lie here.
pub fn run(program: &str, words: &[&str], input: &str) -> String {
    built(&[program]);
    let program = format!(".lake/build/bin/{program}");
    ask(&[&["env", &program], words].concat(), input)
}

/// What the definitions give for each of these cases.
pub fn answers(cases: &[String]) -> Vec<String> {
    let answers = run("answers", &[], &(cases.join("\n") + "\n"));
    let answers: Vec<String> = answers.lines().map(String::from).collect();
    assert_eq!(answers.len(), cases.len(), "each case has an answer");
    answers
}
