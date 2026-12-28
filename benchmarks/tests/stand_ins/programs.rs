//! Programs that nothing can be compared with, and those that can.

use benchmarks::programs::Program;
use benchmarks::records::State;

use crate::place::{FAITHFUL, Project, program, state};

fn unfit(name: &str, text: &str) -> String {
    let (state, reasons) = state(name, FAITHFUL, text);
    assert_eq!((state, reasons.len()), (State::NoReference, 1), "{reasons:?}");
    reasons[0].clone()
}

#[test]
fn what_rustc_cannot_build_is_no_reference() {
    assert_eq!(unfit("foreign", "extern crate elsewhere; fn main() {}"), "can't find crate for `elsewhere`");
}

#[test]
fn a_program_that_does_something_else_each_time_is_no_reference() {
    // Where it lies in memory is up to chance.
    let text = "fn main() { let x = 1; println!(\"{:p}\", &x) }";
    assert_eq!(unfit("changing", text), "it does something else each time it runs");
}

/// What it shows is the same twice in a row and something else later on, as the time of day would be. Here that is the age
/// of its own file, which the stand-in changes as it builds.
#[test]
fn a_program_that_does_something_else_later_is_no_reference() {
    let text = "fn main() { println!(\"{:?}\", std::fs::metadata(\"/program\").unwrap().modified()) }";
    let (state, reasons) = state("later", "touch -d @1 kept/rustc-debug; exec $rustc $all", text);
    let reason = "it does something else each time it runs".to_string();
    assert_eq!((state, reasons), (State::NoReference, vec![reason]));
}

#[test]
fn a_program_that_never_ends_is_no_reference() {
    assert_eq!(unfit("endless", "fn main() { loop {} }"), "it does not come to an end in the time it has");
}

#[test]
fn a_program_that_prints_without_end_is_no_reference() {
    assert_eq!(unfit("chatty", "fn main() { loop { println!(\"more\") } }"), "it writes more than it may");
}

/// It gets an empty input.
#[test]
fn a_program_may_ask_for_input() {
    let text = "fn main() { println!(\"{}\", std::io::stdin().lines().count()) }";
    let script = "with 's/println.*/println!(\"0\") }/'";
    assert_eq!(state("asking", script, text), (State::Possible, vec![]));
}

/// What it misses is not there for ori either, so there is nothing to compare.
#[test]
fn a_program_that_lacks_something_is_no_reference() {
    let text = "fn main() { std::fs::read(\"words.txt\").expect(\"there are no words\"); }";
    let reason =
        "it fails here: there are no words: Os { code: 2, kind: NotFound, message: \"No such file or directory\" }";
    assert_eq!(unfit("lacking", text), reason);
}

#[test]
fn a_program_that_fails_on_purpose_has_to_fail_the_same_way() {
    let program = Program { is_failing: true, ..program("fn main() { println!(\"x\"); std::process::exit(3) }") };
    let state = |name: &str, script: &str| Project::new(name, script, str::to_string).bench().check(&program).unwrap();
    assert_eq!(state("failing", FAITHFUL), (State::Possible, vec![]));
    let wrong = "ori-debug: it ends with 4, and rustc's ends with 3".to_string();
    assert_eq!(state("failing-otherwise", "with 's/exit(3)/exit(4)/'"), (State::Differs, vec![wrong]));
}

/// Outside of the sandbox, the reference would print something else than the stand-in's.
#[test]
fn every_program_runs_in_the_sandbox() {
    let text = "fn main() { println!(\"{}\", std::path::Path::new(\"/launcher\").exists() && !std::path::Path::new(\"/home\").exists()) }";
    let script = "with 's/println.*/println!(\"true\") }/'";
    assert_eq!(state("inside", script, text), (State::Possible, vec![]));
}
