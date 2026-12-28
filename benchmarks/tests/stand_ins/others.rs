//! Builds by another rustc than the pinned one, or by the same one in another way than most people call it.

use std::os::unix::fs::{PermissionsExt, symlink};

use benchmarks::measure::Measured;
use benchmarks::records::{BuildId, Record, State};
use benchmarks::run::run;

use crate::place::{FAITHFUL, Project, at_once, program, toolchain};
use crate::whole::around;

const PROGRAM: &str = "fn main() { println!(\"one\\n{}\", 42); }";

/// A project with one more build, by a script that stands in for a rustc.
fn with_another(name: &str, script: &str) -> Project {
    let project = Project::new(name, FAITHFUL, str::to_string);
    let begin = "rustc=$1; shift; all=$*; while [ \"$1\" != -o ]; do shift; done; source=$3";
    let script = project.scratch.file("other.sh", &format!("{begin}\n{script}\n")).display().to_string();
    project.with_builds(&format!(
        r#"
[[build]]
id = "rustc-other"
compiler = "rustc"
program = "/bin/sh"
profile = "debug"
flags = ["{script}", "{{toolchain}}/bin/rustc", "-C", "panic=abort"]
against = "rustc-debug"
"#
    ))
}

fn measure(project: &Project) -> Measured {
    project.bench().measure(&program(PROGRAM), at_once).unwrap()
}

fn builds(measured: &Measured) -> Vec<&str> {
    measured.samples.keys().map(BuildId::as_str).collect()
}

#[test]
fn it_has_figures_like_all_others() {
    let measured = measure(&with_another("other-same", "exec $rustc $all"));
    assert_eq!((measured.state, &measured.others[..]), (State::Possible, &[][..]));
    assert_eq!(builds(&measured), ["ori-debug", "rustc-debug", "rustc-other"]);
}

#[test]
fn checking_a_program_does_not_need_the_other_compiler() {
    let mut project = with_another("other-absent", "exit 1");
    let other = project.tables.builds.last_mut().unwrap();
    other.program = Some(project.scratch.path.join("absent").display().to_string());
    assert_eq!(project.bench().check(&program(PROGRAM)).unwrap(), (State::Possible, vec![]));
}

/// Whatever goes wrong there is no word against ori, and none against the program.
#[test]
fn what_goes_wrong_there_only_leaves_out_its_own_figures() {
    let changed =
        "changed=${source%/*}/changed.rs; sed s/42/43/ $source > $changed; exec $rustc ${all%$source} $changed";
    let cases = [
        ("other-wrong", changed, "rustc-other: line 2 of its output is `43`, and rustc's is `42`"),
        ("other-fails", "exit 1", "rustc-other: it does not build: the compiler ended with 1"),
    ];
    for (name, script, why) in cases {
        let project = with_another(name, script);
        let measured = measure(&project);
        assert_eq!((measured.state, measured.missing.len(), measured.rounds), (State::Possible, 0, 2), "{name}");
        assert_eq!(
            (measured.others.as_slice(), builds(&measured)),
            (&[why.to_string()][..], vec!["ori-debug", "rustc-debug"])
        );
        assert_eq!(project.bench().check(&program(PROGRAM)).unwrap(), (State::Possible, vec![]));
        assert_eq!(project.bench().unfit(&program(PROGRAM)).unwrap(), [""; 0]);
    }
}

/// Whoever looks on learns why it has no figures, although nothing speaks against the program.
#[test]
fn a_run_says_what_goes_wrong_there() {
    let (_project, mut wanted) = around(with_another("other-said", "exit 1"));
    wanted.only = vec!["own/abc".into()];
    let mut said = vec![];
    let ran = run(&wanted, &mut |line| said.push(line.to_string())).unwrap();
    assert_eq!(ran.failed, [""; 0]);
    let line = said.iter().find(|line| line.contains(" own/abc-problem ")).unwrap();
    let why = "rustc-other: it does not build: the compiler ended with 1";
    assert!(line.contains(" possible, ") && line.ends_with(why), "{line}");
}

/// The records name its version, and no build that its figures are held against.
#[test]
fn a_run_records_it_as_a_build_of_rustc() {
    let another = r#"
[[build]]
id = "rustc-other"
compiler = "rustc"
program = "{toolchains}/other"
profile = "debug"
flags = ["-Z", "unstable-options", "--jobs-frontend", "{cores}", "-C", "panic=abort"]
against = "rustc-debug"
note = "It is another one."
"#;
    let (project, mut wanted) = around(Project::new("other-run", FAITHFUL, str::to_string).with_builds(another));
    wanted.only = vec!["own/abc".into()];
    wanted.toolchain = project.scratch.path.join("pinned");
    symlink(toolchain(), &wanted.toolchain).unwrap();
    let script = r#"#!/bin/sh
if [ "$1" = --version ]; then echo "rustc 9.8.7 (another one)"; exit; fi
echo "$*" >> ../../called
exec ../../pinned/bin/rustc "$@"
"#;
    let other = project.scratch.file("other", script);
    std::fs::set_permissions(other, std::fs::Permissions::from_mode(0o700)).unwrap();
    let ran = run(&wanted, &mut |_| ()).unwrap();
    assert_eq!(ran.failed, [""; 0]);
    let build = ran.records.iter().find_map(|record| match record {
        Record::Build(build) if build.id.as_str() == "rustc-other" => Some(build),
        _ => None,
    });
    let build = build.unwrap();
    assert_eq!((build.against.as_ref(), build.note.as_deref()), (None, Some("It is another one.")));
    assert_eq!(build.version, "9.8.7 (another one)");
    // The number available now can differ from the one at the start of the run.
    let called = project.scratch.read("called");
    let cores = called.split_whitespace().nth(3).unwrap().parse::<std::num::NonZeroUsize>().unwrap();
    let flags = format!("-Z unstable-options --jobs-frontend {cores} -C panic=abort");
    assert_eq!(build.flags.join(" "), flags);
    assert!(called.lines().all(|line| line.starts_with(&flags)), "{called}");
    let is_its_own = |record: &&Record| match record {
        Record::Result(result) => {
            (result.program.as_str(), result.build.as_str()) == ("own/abc-problem", "rustc-other")
        }
        _ => false,
    };
    let figures = ran.records.iter().filter(is_its_own).count();
    assert!(figures > 10, "{figures}");
}
