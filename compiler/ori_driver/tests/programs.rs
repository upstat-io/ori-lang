//! A program does the same whether ori or rustc has built it.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

use std::path::Path;
use std::process::Command;

use ori_samples::{Random, source};

mod support;

use support::{Folder, Seen, for_each, ori, root, run, rustc, sources, text};

fn build(mut compiler: Command, source: &Path, program: &Path, flags: &[&str]) -> Result<(), String> {
    compiler.args(["--crate-name", "program"]).args(flags).arg("-o").arg(program).arg(source);
    let output = compiler.output().unwrap();
    if output.status.success() { Ok(()) } else { Err(format!("{compiler:?} ended with {}", text(&output))) }
}

/// `ours` are options that only ori is given.
fn compare(folder: &Folder, source: &Path, checks: &str, ours: &[&str]) -> Result<(), String> {
    let name = source.file_stem().unwrap().to_str().unwrap();
    let (by_ori, by_rustc) = (folder.file(&format!("{name}.ori")), folder.file(&format!("{name}.rustc")));
    let checks = format!("overflow-checks={checks}");
    build(rustc(), source, &by_rustc, &["-C", "opt-level=3", "-C", &checks])?;
    build(ori(), source, &by_ori, &[&["-C", &checks], ours].concat())?;
    let (got, expected) = (run(&by_ori)?, run(&by_rustc)?);
    if got == expected {
        return Ok(());
    }
    let show = |seen: &Seen| format!("status {:?}\n{}", seen.status, String::from_utf8_lossy(&seen.printed));
    Err(format!("it ends with {}\nand not with {}", show(&got), show(&expected)))
}

#[test]
fn our_own_programs() {
    let folder = Folder::new("programs");
    let sources = sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs"));
    assert!(!sources.is_empty());
    for_each(&sources, |source| compare(&folder, source, "on", &[]));
}

/// These are linked by `cc`, so that all programs go through both ways to link.
#[test]
fn programs_without_overflow_checks() {
    let folder = Folder::new("programs-unchecked");
    let sources = sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs"));
    for_each(&sources, |source| compare(&folder, source, "off", &["-C", "linker=cc"]));
}

#[test]
fn random_programs() {
    let folder = Folder::new("programs-random");
    std::fs::create_dir(folder.file("shared")).unwrap();
    let shared = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs/shared/mod.rs");
    std::fs::copy(shared, folder.file("shared/mod.rs")).unwrap();
    let mut random = Random::default();
    for at in 0..60 {
        std::fs::write(folder.file(&format!("random{at}.rs")), source(&mut random, 12)).unwrap();
    }
    for_each(&sources(&folder.file("")), |source| {
        compare(&folder, source, "on", &[])?;
        compare(&folder, source, "off", &[])
    });
}

#[test]
fn the_benchmark_programs() {
    let folder = Folder::new("programs-benchmarks");
    let sources = sources(&root().join("benchmarks/own"));
    assert!(sources.len() > 50);
    for_each(&sources, |source| compare(&folder, source, "on", &[]));
}
