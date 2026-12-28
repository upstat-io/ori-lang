//! The files of a release, made of a stand-in for ori.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::Result;
use ori_release::{Source, make};

const NAME: &str = "ori-9.8.7-x86_64-unknown-linux-gnu";
const CHANGELOG: &str =
    "# Changelog\n\n## 9.8.7 (2030-01-02): Newer\n\nIt works.\n\n## 9.8.6 (2030-01-01): Older\n\nIt did not.\n";

/// A crate from elsewhere: its name, its licence, and what lies in it by name and text.
type Crate<'a> = (&'a str, &'a str, &'a [(&'a str, &'a str)]);

/// A repository, and a program that is to be released.
struct World(PathBuf);

impl World {
    fn new(name: &str) -> World {
        let world = World(Path::new(env!("CARGO_TARGET_TMPDIR")).join(name));
        if world.0.exists() {
            fs::remove_dir_all(&world.0).unwrap();
        }
        let texts =
            [("README.md", "# Ori"), ("LICENSE-MIT", "MIT"), ("LICENSE-APACHE", "Apache"), ("CHANGELOG.md", CHANGELOG)];
        for (name, text) in texts {
            world.write(&format!("texts/{name}"), text);
        }
        world.program("ori 9.8.7 (front end of rustc 1.0.0)", "2.34");
        world
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(name)).unwrap()
    }

    /// It says this of itself, and asks for this version of the C library as any other program does.
    fn program(&self, says: &str, library: &str) {
        let filled = "# Nobody reads this. ".repeat(10);
        self.write("ori", &format!("#!/bin/sh\n{filled}\necho '{says}'\nexit\n\0GLIBC_2.2.5\0GLIBC_{library}\0"));
        fs::set_permissions(self.0.join("ori"), fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Makes the release, with the licences of the crates that a compiler in this folder has.
    fn make(&self, tag: &str, compiler: PathBuf) -> Result<()> {
        make(&Source { texts: self.0.join("texts"), compiler }, tag, &self.0.join("ori"), &self.0.join("made"))
    }

    fn refuses(&self, tag: &str, because: &str) {
        let error = format!("{:#}", self.make(tag, self.0.join("compiler")).expect_err(because));
        assert!(error.contains(because), "{error}");
        assert!(!self.0.join("made/files/SHA256SUMS").exists());
    }

    /// Writes a compiler that is linked with these crates.
    fn compiler(&self, crates: &[Crate]) {
        let package = |name: &str, license: &str| {
            format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\nlicense = \"{license}\"\n")
        };
        let (mut manifest, mut lock) = (package("ori_driver", "MIT") + "[dependencies]\n", "version = 4\n".to_string());
        let mut needs = vec![];
        for (name, license, files) in crates {
            let folder = format!("compiler/elsewhere/{name}");
            self.write(&format!("{folder}/Cargo.toml"), &package(name, license));
            self.write(&format!("{folder}/.cargo-checksum.json"), r#"{"files":{}}"#);
            self.write(&format!("{folder}/src/lib.rs"), "");
            for (file, text) in *files {
                self.write(&format!("{folder}/{file}"), text);
            }
            manifest += &format!("{name} = \"1.0.0\"\n");
            let source = "registry+https://github.com/rust-lang/crates.io-index";
            lock += &format!("\n[[package]]\nname = \"{name}\"\nversion = \"1.0.0\"\nsource = \"{source}\"\n");
            needs.push(format!(" \"{name}\",\n"));
        }
        lock += &format!(
            "\n[[package]]\nname = \"ori_driver\"\nversion = \"1.0.0\"\ndependencies = [\n{}]\n",
            needs.concat()
        );
        self.write("compiler/Cargo.toml", &format!("{manifest}\n[workspace]\n"));
        self.write("compiler/Cargo.lock", &lock);
        self.write("compiler/src/lib.rs", "");
        self.write("compiler/frontend/COPYRIGHT", "Of many people");
        let here = "[source.crates-io]\nreplace-with = \"here\"\n[source.here]\ndirectory = \"elsewhere\"\n";
        self.write("compiler/.cargo/config.toml", here);
    }
}

fn run(command: &mut Command) -> String {
    let output = command.output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn a_release_holds_the_program_and_the_licences_of_all_that_is_in_it() {
    let world = World::new("whole");
    world.make("v9.8.7", Source::here().unwrap().compiler).unwrap();
    let made = world.0.join("made");
    let names = |folder: &Path| {
        let mut names: Vec<_> =
            fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    };
    assert_eq!(names(&made), ["files", "notes.md"]);
    assert_eq!(names(&made.join("files")), ["SHA256SUMS".to_string(), format!("{NAME}.tar.gz")]);
    assert_eq!(world.read("made/notes.md"), "It works.\n\n[How to install it](https://ori-lang.com/try/)\n");

    // This is what somebody does who loads it.
    run(Command::new("sha256sum").current_dir(made.join("files")).args(["--check", "SHA256SUMS"]));
    run(Command::new("tar").current_dir(&world.0).args(["-xzf", &format!("made/files/{NAME}.tar.gz")]));
    let unpacked = world.0.join(NAME);
    assert_eq!(names(&unpacked), ["LICENSE-APACHE", "LICENSE-MIT", "README.md", "bin", "licences"]);
    assert_eq!(run(Command::new(unpacked.join("bin/ori")).arg("-V")), "ori 9.8.7 (front end of rustc 1.0.0)\n");
    let library = world.read(&format!("{NAME}/licences/rust-library.html"));
    assert!(library.contains("The Rust Project Developers"));
    // jemalloc is written in C and lies within a crate, and that crate has other licences itself.
    let others = world.read(&format!("{NAME}/licences/others.txt"));
    for part in
        ["rustc's front end", "The Rust Project Contributors", "tikv-jemalloc-sys", "Jason Evans", "Unicode, Inc."]
    {
        assert!(others.contains(part), "{part}");
    }
}

#[test]
fn every_licence_stands_there_once_with_all_that_it_belongs_to() {
    let world = World::new("licences");
    world.compiler(&[
        ("broken_elsewhere", "MIT", &[("LICENSE", "Do what\nyou like.\n")]),
        (
            "deep",
            "MIT",
            &[
                ("LICENSE", "Do what you\nlike."),
                ("from/others/COPYING", "But name us."),
                ("src/licence.rs", "// code"),
            ],
        ),
        ("silent", "MIT/Apache-2.0", &[]),
    ]);
    world.make("v9.8.7", world.0.join("compiler")).unwrap();
    run(Command::new("tar").current_dir(&world.0).args(["-xzf", &format!("made/files/{NAME}.tar.gz")]));
    let others = world.read(&format!("{NAME}/licences/others.txt"));
    let parts: Vec<_> = others.split(&"=".repeat(100)).skip(1).map(str::trim).collect();
    assert_eq!(
        parts,
        [
            "broken_elsewhere 1.0.0, deep 1.0.0\n\nDo what\nyou like.",
            "deep 1.0.0\n\nBut name us.",
            "rustc's front end\n\nOf many people",
            "silent 1.0.0\n\nApache",
        ]
    );
}

#[test]
fn what_is_not_right_is_no_release() {
    let world = World::new("tag");
    world.refuses("v9.8.6", "the tag is v9.8.6, but the program calls itself 9.8.7");

    let world = World::new("unknown");
    world.program("ori, the newest one", "2.34");
    world.refuses("v9.8.7", "does not say its version");

    for newer in ["2.35", "2.39", "3.0", "ABI_DT_RELR"] {
        let world = World::new("newer");
        world.program("ori 9.8.7", newer);
        world.refuses("v9.8.7", &format!("the program asks for the C library {newer}, but it has to run with 2.34"));
    }

    let world = World::new("nothing-new");
    world.write("texts/CHANGELOG.md", "# Changelog\n");
    world.refuses("v9.8.7", "has no part about 9.8.7");

    let world = World::new("poor");
    world.compiler(&[("poor", "MIT", &[])]);
    world.refuses("v9.8.7", "poor 1.0.0 says MIT, but brings no text of it");
}
