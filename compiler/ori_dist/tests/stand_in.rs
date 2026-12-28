//! The steps that build ori, on a small program that stands in for it.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;

use ori_dist::Recipe;

const PROGRAM: &str = include_str!("stand_in/program.rs");
/// Keeps the flags that rustc was called with, so that the program can tell them.
const BUILD: &str = r#"fn main() {
    let flags = std::env::var("CARGO_ENCODED_RUSTFLAGS").unwrap();
    println!("cargo::rustc-env=FLAGS={}", flags.replace('\u{1f}', " "));
}
"#;
const PACKAGE: &str = "[package]
name = \"stand_in\"
version = \"0.1.0\"
edition = \"2024\"

[workspace]

";
const LOCK: &str = "version = 4\n\n[[package]]\nname = \"stand_in\"\nversion = \"0.1.0\"\n";

/// A workspace with the stand-in, and a training of one program for each kind of crate.
struct Project(PathBuf);

impl Project {
    fn new(name: &str, trained_with: &str) -> Project {
        let project =
            Project(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.local/compiler-tests/dist").join(name));
        // What a test that failed has left behind.
        project.remove();
        let ours = include_str!("../../Cargo.toml");
        let profile = ours.split_once("[profile.dist]").expect("there is a profile for it").1;
        let profile = profile.split("\n[").next().unwrap();
        // One crate has this hundreds of times. Beside what runs for each letter, what runs once for each crate is rare.
        let letters = "a".repeat(4096);
        let files = [
            ("Cargo.toml", format!("{PACKAGE}[profile.dist]{profile}")),
            ("Cargo.lock", LOCK.to_string()),
            ("build.rs", BUILD.to_string()),
            ("src/main.rs", PROGRAM.to_string()),
            ("training/whole/one.rs", format!("pub fn main() {{ let _ = \"{trained_with}\"; }}\n")),
            ("training/numbers/two.rs", format!("pub fn main() {{}}\n// {letters}\n")),
        ];
        for (file, text) in files {
            let file = project.file(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        project
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn remove(&self) {
        if self.0.exists() {
            std::fs::remove_dir_all(&self.0).unwrap();
        }
    }

    /// Everything that is not about where something lies is as for ori.
    fn recipe(&self) -> Recipe {
        Recipe {
            workspace: self.0.clone(),
            scratch: self.file("scratch"),
            package: "stand_in".to_string(),
            program: "stand_in".to_string(),
            training: self.file("training"),
            ..Recipe::ori()
        }
    }

    /// Builds it and gives what was said.
    fn build(&self) -> anyhow::Result<Vec<String>> {
        let mut said = vec![];
        ori_dist::build(&self.recipe(), &self.file("result"), &mut |line| said.push(line.to_string()))?;
        Ok(said)
    }

    /// Nobody gets a program that is not right, and nothing lies around.
    fn refuses(&self, because: &str) {
        let error = format!("{:#}", self.build().expect_err("that must not work"));
        assert!(error.contains(because), "{error}");
        assert!(!self.file("result").exists());
        assert!(!self.file("scratch/work").exists());
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        // After a failure the files say more than the message.
        if !std::thread::panicking() {
            self.remove();
        }
    }
}

#[test]
fn a_program_is_built_by_what_it_has_counted() {
    let project = Project::new("usual", "refused");
    // Somebody may have been stopped in the middle, and what is left of that does not count.
    let left = project.file("scratch/work/counts");
    std::fs::create_dir_all(&left).unwrap();
    std::fs::write(left.join("left.profraw"), "half of a file").unwrap();
    assert_eq!(project.build().unwrap().len(), 4);
    let result = project.file("result");
    let says = String::from_utf8(Command::new(&result).output().unwrap().stdout).unwrap();
    let (flags, places) = says.split_once('\n').unwrap();
    assert!(flags.contains("-Cprofile-use=") && !flags.contains("-Cprofile-generate="), "{flags}");
    for flag in Recipe::ori().flags {
        assert!(flags.contains(&flag), "{flags}");
    }
    // What runs first lies in front, also if it does not run often, and what never runs lies behind.
    let places: Vec<usize> = places.lines().map(|place| place.parse().unwrap()).collect();
    assert!(places.len() == 3 && places.is_sorted(), "{places:?}");
    // So does a part of a function that never runs, but none that runs seldom.
    let bytes = std::fs::read(&result).unwrap();
    let has = |name: &str| bytes.windows(name.len()).any(|place| place == name.as_bytes());
    assert!(has("\0count_letters\0") && has("\0count_letters.cold\0"));
    assert!(has("\0refuse\0") && !has("\0refuse.cold\0"));
    // It works, and it lies at a fixed address.
    let source = project.file("source");
    std::fs::write(&source, "a banana").unwrap();
    assert!(Command::new(&result).arg("-o").arg(project.file("written")).arg(&source).status().unwrap().success());
    let written = std::fs::read_to_string(project.file("written")).unwrap();
    assert!(written.starts_with("[4, 1, 0,"), "{written}");
    const FIXED: [u8; 2] = [2, 0];
    assert_eq!(bytes[16..18], FIXED);
    assert_eq!(std::fs::read_dir(project.file("scratch")).unwrap().count(), 0);
}

#[test]
fn a_program_that_breaks_down_is_no_result() {
    Project::new("broken", "broken").refuses("the compiler has failed at whole-one.rs");
}

/// It has not seen the crate, so it has learned nothing.
#[test]
fn a_program_that_refuses_an_option_is_no_result() {
    Project::new("confused", "confused").refuses("error: ori does not support this option yet");
}

#[test]
fn a_program_that_does_not_always_count_is_no_result() {
    Project::new("silent", "silent").refuses("of 8 runs, only 4 have written down what they counted");
}

#[test]
fn a_program_that_does_something_else_afterwards_is_no_result() {
    Project::new("changing", "changing").refuses("the program does not do the same");
}

#[test]
fn what_rustc_refuses_is_no_result() {
    let project = Project::new("wrong", "nothing");
    std::fs::write(project.file("src/main.rs"), "fn main() { 1 }\n").unwrap();
    project.refuses("stand_in cannot be built");
}

/// Otherwise the same sources would give something else another day.
#[test]
fn what_does_not_say_its_versions_is_no_result() {
    let project = Project::new("open", "nothing");
    std::fs::remove_file(project.file("Cargo.lock")).unwrap();
    project.refuses("stand_in cannot be built");
}

#[test]
fn nobody_builds_where_somebody_else_does() {
    let project = Project::new("taken", "nothing");
    std::fs::create_dir(project.file("scratch")).unwrap();
    let folder = File::open(project.file("scratch")).unwrap();
    folder.lock().unwrap();
    project.refuses("somebody else works in");
}

#[test]
fn a_place_that_is_not_there_shows_at_once() {
    let project = Project::new("nowhere", "nothing");
    let result = ori_dist::build(&project.recipe(), &project.file("no/folder"), &mut |_| panic!("it does nothing"));
    assert!(format!("{:#}", result.unwrap_err()).contains("there is no folder"));
}
