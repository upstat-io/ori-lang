//! What a correct program uses and this compiler does not have yet is named, at the place where it stands.
//!
//! In the sources, `//~ something` at the end of a line stands for the message that ori does not support something yet,
//! about that line. Several of them are separated by `|`. On a line of its own it stands for a message that is about no
//! line of this source.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

mod support;

use std::path::Path;

use support::{Folder, for_each, ori, root, rustc, sources, text};

/// Each message as the line that it is about, if any, and what it names. They are in order, and all of them count: what
/// is said twice about a line is there twice.
type Refusals = Vec<(Option<usize>, String)>;

fn expected(source: &str) -> Refusals {
    let mut refusals = Refusals::new();
    for (number, line) in source.lines().enumerate() {
        let Some((code, all)) = line.split_once("//~ ") else { continue };
        let line = (!code.trim().is_empty()).then_some(number + 1);
        refusals.extend(all.split(" | ").map(|what| (line, what.trim().to_string())));
    }
    refusals.sort();
    refusals
}

/// Fails with the message if there is another error than that something is not supported.
fn given(said: &str, source: &Path) -> Result<Refusals, String> {
    let mut refusals = Refusals::new();
    for message in said.split_terminator("\n\n").filter(|message| message.starts_with("error")) {
        let (first, rest) = message.split_once('\n').unwrap_or((message, ""));
        if first.starts_with("error: aborting due to") {
            continue;
        }
        let what = first.strip_prefix("error: ori does not support ").and_then(|what| what.strip_suffix(" yet"));
        let place = rest.lines().next().and_then(|line| line.trim_start().strip_prefix("--> "));
        // The rest are places in a library.
        let of_source = place.and_then(|place| place.strip_prefix(source.to_str()?)?.strip_prefix(':'));
        let line = of_source.and_then(|line| line.split(':').next()?.parse().ok());
        refusals.push((line, what.ok_or(message)?.to_string()));
    }
    refusals.sort();
    Ok(refusals)
}

#[test]
fn what_is_missing_is_named() {
    check_all("refusals", true);
}

/// Something is wrong with these programs that ori does not look for yet. All the more it must not let them pass.
#[test]
fn what_is_missing_hides_no_mistake() {
    check_all("refusals/mistaken", false);
}

fn check_all(programs: &str, are_correct: bool) {
    let sources = sources(&root().join("compiler/ori_driver/tests").join(programs));
    assert!(!sources.is_empty());
    let folder = Folder::new(&programs.replace('/', "-"));
    for_each(&sources, |source| {
        let expected = expected(&std::fs::read_to_string(source).unwrap());
        assert!(!expected.is_empty(), "{} says nothing about what is refused", source.display());
        check(source, are_correct, &expected, &folder)
    });
}

fn check(source: &Path, is_correct: bool, expected: &Refusals, folder: &Folder) -> Result<(), String> {
    let judged = rustc().args(["--emit=metadata", "--out-dir"]).arg(folder.file("")).arg(source).output().unwrap();
    if judged.status.success() != is_correct {
        let has_to = if is_correct { "accept" } else { "refuse" };
        return Err(format!("rustc has to {has_to} it\n{}", text(&judged)));
    }
    let refused = ori().arg("--out-dir").arg(folder.file("")).arg(source).output().unwrap();
    if refused.status.code() != Some(1) {
        return Err(format!("ori has to refuse it\n{}", text(&refused)));
    }
    let given = given(&String::from_utf8_lossy(&refused.stderr), source)?;
    if given == *expected { Ok(()) } else { Err(format!("ori refuses {given:#?}\nand not {expected:#?}")) }
}
