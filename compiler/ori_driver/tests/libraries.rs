//! ori finds Rust's own libraries on every machine that has them, and says what to do on those that have not.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

mod support;

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

use support::{Folder, root, rustc, text};

const TARGET: &str = "x86_64-unknown-linux-gnu";

/// The Rust that both compilers use here.
fn toolchain() -> PathBuf {
    let output = rustc().args(["--print", "sysroot"]).output().unwrap();
    String::from_utf8(output.stdout).unwrap().trim().into()
}

/// A machine that only exists for one test: an ori, and the home of whoever calls it.
struct Machine(Folder);

impl Machine {
    fn new(name: &str) -> Machine {
        let folder = Folder::new(name);
        std::fs::create_dir_all(folder.file("ori/bin")).unwrap();
        std::fs::create_dir_all(folder.file("home")).unwrap();
        // The same file under a second name, since it is large.
        std::fs::hard_link(env!("CARGO_BIN_EXE_ori"), folder.file("ori/bin/ori")).unwrap();
        Machine(folder)
    }

    /// Puts the libraries into a folder where rustup would have them.
    fn install(&self, rustup: &str) -> PathBuf {
        let toolchains = self.0.file(rustup).join("toolchains");
        std::fs::create_dir_all(&toolchains).unwrap();
        let place = toolchains.join(format!("1.99.1-{TARGET}"));
        symlink(toolchain(), &place).unwrap();
        place
    }

    fn ori(&self) -> Command {
        let mut command = Command::new(self.0.file("ori/bin/ori"));
        command.env("HOME", self.0.file("home")).env_remove("RUSTUP_HOME").env("RUSTC_BOOTSTRAP", "1");
        command.args(["--edition", "2024", "-Z", "unstable-options", "-C", "panic=immediate-abort"]);
        command.arg(root().join("compiler/ori_driver/tests/output/seven.rs"));
        command.arg("--out-dir").arg(self.0.file(""));
        command
    }

    /// Compiles a program and fails unless the libraries come from this place.
    fn uses(&self, command: &mut Command, place: &Path) {
        let output = command.args(["--emit=dep-info,link", "-Z", "binary-dep-depinfo"]).output().unwrap();
        assert!(output.status.success(), "{}", text(&output));
        assert_eq!(Command::new(self.0.file("seven")).status().unwrap().code(), Some(7));
        let read = std::fs::read_to_string(self.0.file("seven.d")).unwrap();
        let core = place.join("lib/rustlib").join(TARGET).join("lib/libcore-");
        assert!(read.contains(core.to_str().unwrap()), "not from {}: {read}", core.display());
    }
}

#[test]
fn the_libraries_beside_ori_come_first() {
    let machine = Machine::new("libraries-beside");
    machine.install("home/.rustup");
    symlink(toolchain().join("lib"), machine.0.file("ori/lib")).unwrap();
    machine.uses(&mut machine.ori(), &machine.0.file("ori"));
}

#[test]
fn those_of_rustup_are_found_wherever_it_keeps_them() {
    let machine = Machine::new("libraries-of-rustup");
    let usual = machine.install("home/.rustup");
    machine.uses(&mut machine.ori(), &usual);
    // As in rustup, an empty name counts as none.
    machine.uses(machine.ori().env("RUSTUP_HOME", ""), &usual);
    let elsewhere = machine.install("elsewhere");
    machine.uses(machine.ori().env("RUSTUP_HOME", machine.0.file("elsewhere")), &elsewhere);
}

#[test]
fn those_of_another_version_are_passed_over() {
    let machine = Machine::new("libraries-of-another-version");
    let others = machine.0.file("ori/lib/rustlib").join(TARGET).join("lib");
    std::fs::create_dir_all(&others).unwrap();
    std::fs::write(others.join("libcore-0123456789abcdef.rlib"), "").unwrap();
    let place = machine.install("home/.rustup");
    machine.uses(&mut machine.ori(), &place);
}

#[test]
fn a_place_can_be_named() {
    let machine = Machine::new("libraries-named");
    machine.install("home/.rustup");
    let place = machine.install("elsewhere");
    machine.uses(machine.ori().arg("--sysroot").arg(&place), &place);
}

#[test]
fn without_them_ori_says_where_it_has_looked_and_what_helps() {
    let machine = Machine::new("no-libraries");
    let output = machine.ori().output().unwrap();
    let said = text(&output);
    assert_eq!(output.status.code(), Some(1), "{said}");
    let places = ["ori", &format!("home/.rustup/toolchains/1.99.1-{TARGET}")].map(|place| {
        let place = machine.0.file(place).join("lib/rustlib").join(TARGET).join("lib");
        format!("they are not in `{}`", place.display())
    });
    for part in [
        "error: the libraries of Rust 1.99.1 were not found",
        &places[0],
        &places[1],
        "`rustup toolchain install 1.99.1",
    ] {
        assert!(said.contains(part), "{part} is missing in {said}");
    }
    assert!(!machine.0.file("seven").exists());
    // Whoever reads messages as JSON gets this one so, too.
    let output = machine.ori().arg("--error-format=json").output().unwrap();
    let said = String::from_utf8(output.stderr).unwrap();
    assert!(said.lines().all(|line| line.starts_with('{') && line.ends_with('}')), "{said}");
}

#[test]
fn questions_about_ori_need_no_libraries() {
    let machine = Machine::new("questions-without-libraries");
    for question in ["--version", "--help", "--explain=E0308", "-Chelp", "-Whelp", "--print=cfg"] {
        let output = machine.ori().arg(question).output().unwrap();
        assert!(output.status.success() && output.stdout.len() > 20, "{question}: {}", text(&output));
        assert!(output.stderr.is_empty(), "{question}: {}", text(&output));
    }
}
