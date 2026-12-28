//! What a compiler may do wrong, and what becomes of it.

use benchmarks::records::State;

use crate::place::{FAITHFUL, Project, program, state};

const PROGRAM: &str = "fn main() { println!(\"one\\n{}\", 42); }";

fn one(reason: &str) -> Vec<String> {
    vec![reason.to_string()]
}

#[test]
fn one_that_does_all_as_rustc_does_makes_it_possible() {
    assert_eq!(state("faithful", FAITHFUL, PROGRAM), (State::Possible, vec![]));
}

#[test]
fn a_wrong_output_is_a_difference() {
    let wrong = one("ori-debug: line 2 of its output is `43`, and rustc's is `42`");
    assert_eq!(state("wrong-output", "with s/42/43/", PROGRAM), (State::Differs, wrong));
}

#[test]
fn a_wrong_exit_status_is_a_difference() {
    let wrong = one("ori-debug: it ends with 1, and rustc's ends with 0");
    let program = "fn main() { std::process::exit(0) }";
    assert_eq!(state("wrong-status", "with 's/exit(0)/exit(1)/'", program), (State::Differs, wrong));
}

#[test]
fn a_program_that_does_not_end_is_a_difference() {
    let wrong = one("ori-debug: it does not come to an end, and rustc's ends with 0");
    assert_eq!(state("wrong-end", "with 's/fn main() {/&loop {}/'", PROGRAM), (State::Differs, wrong));
}

#[test]
fn a_file_that_is_no_program_is_a_difference() {
    let wrong = one("ori-debug: it is no program that can be started, and rustc's ends with 0");
    assert_eq!(state("no-program", "echo nonsense > $output; chmod +x $output", PROGRAM), (State::Differs, wrong));
}

/// What a script does to show an error.
fn error(message: &str) -> String {
    format!(r#"echo '{{"message":"{message}","level":"error"}}' >&2;"#)
}

const REFUSAL: &str = "ori does not support arrays yet";

#[test]
fn what_is_refused_is_missing() {
    let strings = error("ori does not support strings yet");
    let script = format!("{strings}{}{strings} exit 1", error(REFUSAL));
    let missing = vec!["arrays".to_string(), "strings".to_string()];
    assert_eq!(state("refusal", &script, PROGRAM), (State::NotYet, missing));
}

/// The state of a program that rustc builds and ori does not, though it is not only something that ori lacks.
fn not_built(why: &str) -> (State, Vec<String>) {
    (State::Differs, one(&format!("ori-debug: it does not build: {why}")))
}

#[test]
fn a_mistake_that_a_right_program_does_not_have_is_a_difference() {
    let script = format!("{} exit 1", error("mismatched types"));
    assert_eq!(state("accused", &script, PROGRAM), not_built("mismatched types"));
    // Not even something that is missing as well can excuse it.
    let script = format!("{}{script}", error(REFUSAL));
    assert_eq!(state("accused-and-refused", &script, PROGRAM), not_built("mismatched types"));
}

#[test]
fn a_success_without_a_program_is_a_difference() {
    assert_eq!(state("nothing", "exit 0", PROGRAM), not_built("the compiler wrote no program"));
}

#[test]
fn a_program_from_a_failure_does_not_count() {
    assert_eq!(state("failure", "$rustc $all; exit 1", PROGRAM), not_built("the compiler ended with 1"));
}

#[test]
fn a_crash_is_a_difference() {
    let script = "echo 'out of luck' >&2; kill -SEGV $$";
    let crashed = not_built("the compiler was stopped by signal 11: out of luck");
    assert_eq!(state("crash", script, PROGRAM), crashed);
    assert_eq!(state("refusal-and-crash", &format!("{}{script}", error(REFUSAL)), PROGRAM), crashed);
}

/// It stops itself instead of keeping a processor busy, so only the clock can end it.
#[test]
fn one_that_hangs_ends_by_the_clock() {
    let project = Project::in_a_hurry("hanging", "kill -STOP $$", 3);
    let begin = std::time::Instant::now();
    let checked = project.bench().check(&program(PROGRAM)).unwrap();
    assert_eq!(checked, not_built("the compiler did not come to an end"));
    assert!(begin.elapsed().as_secs() >= 3);
}

/// A compiler that stays in memory would know the program already at its next clean build.
#[test]
fn nothing_that_a_compiler_starts_outlives_it() {
    let project = Project::new(
        "staying",
        "$rustc $all && (setsid sh -c 'echo $$ > staying; kill -STOP $$' &)\nwhile [ ! -s staying ]; do :; done",
        str::to_string,
    );
    let (state, missing) = project.bench().check(&program(PROGRAM)).unwrap();
    assert_eq!((state, missing), (State::Possible, vec![]));
    let left: i32 = project.scratch.read("work/staying").trim().parse().unwrap();
    assert!(!std::path::Path::new(&format!("/proc/{left}")).exists());
}
