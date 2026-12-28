//! One whole run in a small project: from its folders to the records and the report.

use std::collections::BTreeSet;
use std::fs::File;
use std::process::Command;

use benchmarks::ori::Ori;
use benchmarks::records::{self, BuildId, Outcome, Record, Run, State};
use benchmarks::report::report;
use benchmarks::run::{Ran, Wanted, run};
use rustix::fs::{FlockOperation, flock};

use crate::place::{FAITHFUL, Project, RUNNER, rustc, toolchain};

/// One of our own programs, written as all of them are.
const OWN: &str = r#"#![no_std]
#![no_main]

mod shared;

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    shared::number(6 * 7);
    shared::line();
    0
}
"#;
const SHARED: [&str; 2] = [include_str!("../../own/shared/mod.rs"), include_str!("../../own/shared/numbers.rs")];
const TASKS: &str = r#"
[[task]]
id = "A+B"
title = "A+B"
url = "https://example.invalid/wiki/A%2BB"

[[task]]
id = "ABC-problem"
title = "ABC problem"
url = "https://example.invalid/wiki/ABC_problem"

[[task]]
id = "Echo"
title = "Echo"
url = "https://example.invalid/wiki/Echo"
"#;

/// What was found out about the published programs with this rustc. It would word the last line in another way.
fn tried(rustc: &str) -> String {
    format!(
        "rustc = \"{rustc}\"\n\n[edition]\n\"a+b-1\" = \"2015\"\n\"a+b-2\" = \"2024\"\necho = \"2024\"\n\n\
         [unfit]\necho = [\"it needs something from elsewhere\"]\n"
    )
}

fn project(name: &str, script: &str) -> (Project, Wanted) {
    around(Project::new(name, script, str::to_string))
}

/// Gives a project everything that a run needs.
pub fn around(project: Project) -> (Project, Wanted) {
    let scratch = &project.scratch;
    for table in ["settings.toml", "builds.toml", "metrics.toml"] {
        scratch.file(&format!("benchmarks/{table}"), &scratch.read(&format!("tables/{table}")));
    }
    scratch.file("benchmarks/tasks.toml", TASKS);
    scratch.file("benchmarks/own/abc-problem.rs", OWN);
    scratch.file("benchmarks/own/shared/mod.rs", SHARED[0]);
    scratch.file("benchmarks/own/shared/numbers.rs", SHARED[1]);
    // Only the old edition has names without `dyn`.
    scratch.file(
        "benchmarks/published/A+B/a+b-1.rs",
        "fn main() { let x: Box<Fn(i32) -> i32> = Box::new(|x| x + 1); println!(\"{}\", x(1)) }",
    );
    // The settings say that this one means to fail.
    scratch.file("benchmarks/published/A+B/a+b-2.rs", "fn main() { std::process::exit(3) }");
    scratch.file("benchmarks/published/Echo/echo.rs", "extern crate elsewhere;\nfn main() {}\n");
    scratch.file("benchmarks/published/tried.toml", &tried(&rustc()));
    let wanted = Wanted {
        folder: scratch.path.join("benchmarks"),
        place: "benchmarks".into(),
        launcher: RUNNER.into(),
        toolchain: toolchain(),
        ori: Ori::Given(project.ori.clone()),
        commit: "c0ffee".into(),
        only: vec!["a+b".into(), "echo".into(), "own/abc".into()],
        scratch: scratch.path.join("run"),
        lock: scratch.path.join("lock"),
        out: scratch.path.join("records.jsonl"),
    };
    (project, wanted)
}

/// Knows no closures. Whoever wants to measure meanwhile has to wait.
const SCRIPT: &str = r#"
flock --nonblock ../../lock true && echo free >> ../../lock-was
if grep -q Fn $source; then echo '{"message":"ori does not support closures yet","level":"error"}' >&2; exit 1; fi
exec $rustc $all
"#;

#[test]
fn a_run_gives_all_records_in_an_order_that_can_be_loaded() {
    let (project, wanted) = project("whole", SCRIPT);
    let mut said = vec![];
    let Ran { records: all, failed } = run(&wanted, &mut |line| said.push(line.to_string())).unwrap();
    assert_eq!(failed, [""; 0]);
    // Other tests start programs at the same time, and one of these may hold the lock for a moment before it begins.
    said.retain(|line| !line.starts_with("somebody else"));
    assert_eq!(said.len(), 4, "{said:?}");
    assert!(!wanted.scratch.exists() && !project.scratch.path.join("lock-was").exists());
    assert_eq!(records::from_lines(&records::to_lines(&all)).unwrap(), all);

    assert_in_order(&all);

    let builds = all.iter().filter_map(|record| if let Record::Build(build) = record { Some(build) } else { None });
    let builds: Vec<_> = builds
        .map(|build| (build.id.as_str(), build.against.as_ref().map(BuildId::as_str), build.note.as_deref()))
        .collect();
    assert_eq!(
        builds,
        [("rustc-debug", None, None), ("ori-debug", Some("rustc-debug"), Some("It is a stand-in."))],
        "each with its partner and its note"
    );

    let programs =
        all.iter().filter_map(|record| if let Record::Program(program) = record { Some(program) } else { None });
    let programs: Vec<_> = programs
        .map(|program| (program.id.as_str(), program.state, program.missing.join(","), program.lines))
        .collect();
    let lines = |text: &str| text.lines().count() as u64;
    let expected = [
        ("own/abc-problem", State::Possible, "".to_string(), lines(OWN) + SHARED.map(lines).iter().sum::<u64>()),
        ("a+b-1", State::NotYet, "closures".to_string(), 1),
        ("a+b-2", State::Possible, "".to_string(), 1),
        ("echo", State::NoReference, "it needs something from elsewhere".to_string(), 2),
    ];
    assert_eq!(programs, expected);

    let run = the_run(&all);
    assert_eq!((run.release.as_str(), run.commit.as_str(), run.id.as_str()), ("0.0.9", "c0ffee", run.at.as_str()));
    assert!(run.ms > 0 && (0.0..=1.0).contains(&run.busy) && run.machine.cores > 0);
    assert!(run.partial, "nobody asked for the large program");

    let results: Vec<_> =
        all.iter().filter_map(|record| if let Record::Result(result) = record { Some(result) } else { None }).collect();
    let measured: BTreeSet<_> = results.iter().map(|result| (result.program.as_str(), result.build.as_str())).collect();
    assert_eq!(
        measured,
        [
            ("a+b-2", "ori-debug"),
            ("a+b-2", "rustc-debug"),
            ("own/abc-problem", "ori-debug"),
            ("own/abc-problem", "rustc-debug"),
        ]
        .into(),
        "only what ori can build"
    );
    assert!(results.iter().all(|result| result.run == run.id && result.value.samples > 0));
    for (program, build) in measured {
        let shown = |metric: String| {
            let is_it = |result: &&&Outcome| {
                (result.program.as_str(), result.build.as_str(), result.metric.as_str()) == (program, build, &metric)
            };
            results.iter().find(is_it).map(|result| result.value.value)
        };
        for what in ["compile.clean", "compile.changed"] {
            let steps = project.tables.steps.iter().map(|step| shown(format!("{what}.{}", step.id)));
            let (steps, whole) = (steps.sum::<Option<f64>>().unwrap(), shown(format!("{what}.clock")).unwrap());
            assert!((steps - whole).abs() < 0.01, "{program} with {build}: {steps} of {whole} ms");
        }
    }

    let report = report(&all);
    assert_eq!(report.lines().filter(|line| line.starts_with("own/abc-problem ")).count(), 1, "{report}");
    assert!(
        report.contains("the middle of 2 programs")
            && report.contains("    1 own possible")
            && !report.contains("a+b-1"),
        "{report}"
    );
}

/// Whatever a record refers to must have come before it.
fn assert_in_order(records: &[Record]) {
    let kind = |record: &Record| match record {
        Record::Source(_) => 0,
        Record::Metric(_) => 1,
        Record::Build(_) => 2,
        Record::Task(_) => 3,
        Record::Program(_) => 4,
        Record::Run(_) => 5,
        Record::Result(_) => 6,
    };
    assert!(records.is_sorted_by_key(kind));
    let mut builds = BTreeSet::new();
    let mut tasks = BTreeSet::new();
    let mut programs = BTreeSet::new();
    let mut metrics = BTreeSet::new();
    let mut run = None;
    for record in records {
        match record {
            Record::Source(_) => {}
            Record::Metric(metric) => assert!(metrics.insert(&metric.id)),
            Record::Build(build) => {
                assert!(build.against.as_ref().is_none_or(|id| builds.contains(id)));
                assert!(builds.insert(&build.id));
            }
            Record::Task(task) => assert!(tasks.insert(&task.id)),
            Record::Program(program) => {
                assert!(program.task.as_ref().is_none_or(|id| tasks.contains(id)));
                assert!(programs.insert(&program.id));
            }
            Record::Run(one) => assert!(run.replace(&one.id).is_none()),
            Record::Result(result) => {
                assert_eq!(run, Some(&result.run));
                assert!(programs.contains(&result.program) && builds.contains(&result.build));
                assert!(metrics.contains(&result.metric));
            }
        }
    }
}

fn the_run(records: &[Record]) -> &Run {
    let runs = records.iter().filter_map(|record| if let Record::Run(run) = record { Some(run) } else { None });
    let [run] = runs.collect::<Vec<_>>()[..] else { panic!("one run, one record") };
    run
}

fn programs(records: &[Record]) -> Vec<&str> {
    let programs = records.iter().filter_map(|record| {
        let Record::Program(program) = record else { return None };
        Some(program.id.as_str())
    });
    programs.collect()
}

#[test]
fn a_run_without_an_ori_or_a_program_is_refused() {
    let (project, wanted) = project("refused", SCRIPT);
    let settings = project.scratch.read("benchmarks/settings.toml");
    project.scratch.file("benchmarks/settings.toml", &settings.replace("[\"a+b-2\"]", "[\"a+b-2\", \"a+b-9\"]"));
    let unknown = "no program has these names, which the settings list as failing: a+b-9";
    assert_eq!(run(&wanted, &mut |_| {}).unwrap_err().to_string(), unknown);
    project.scratch.file("benchmarks/settings.toml", &settings);
    let nothing = Wanted { only: vec!["zebra".into()], folder: wanted.folder.clone(), ..copy(&wanted) };
    assert_eq!(run(&nothing, &mut |_| {}).unwrap_err().to_string(), "there is no program like zebra");
    std::fs::remove_file(wanted.folder.join("published/Echo/echo.rs")).unwrap();
    let fewer = run(&wanted, &mut |_| {}).unwrap_err().to_string();
    assert_eq!(fewer, "1 published programs are not here. Run `benchmarks import`");
    std::fs::write(wanted.folder.join("published/Echo/echo.rs"), "").unwrap();
    std::fs::write(wanted.folder.join("published/Echo/more.rs"), "").unwrap();
    let more = run(&wanted, &mut |_| {}).unwrap_err().to_string();
    assert_eq!(more, "nobody has tried more yet. Run `benchmarks try`");
    std::fs::remove_file(wanted.folder.join("published/Echo/more.rs")).unwrap();
    let without = Wanted { ori: Ori::Given("/none/ori".into()), ..copy(&wanted) };
    assert_eq!(run(&without, &mut |_| {}).unwrap_err().to_string(), "there is no ori at /none/ori");
}

/// Here the compiler ends the launcher that has started it, and with it everything that could have been measured. The
/// others stand for all programs even so.
#[test]
fn a_program_that_cannot_be_measured_does_not_end_the_run() {
    let script = format!("grep -q Fn $source && kill -KILL $PPID\n{SCRIPT}");
    let (_project, mut wanted) = project("unlucky", &script);
    wanted.only.clear();
    let Ran { records, failed } = run(&wanted, &mut |_| {}).unwrap();
    assert!(failed.len() == 1 && failed[0].starts_with("a+b-1: the launcher failed"), "{failed:?}");
    assert_eq!(programs(&records), ["own/abc-problem", "own/large", "a+b-2", "echo"]);
    assert!(!the_run(&records).partial);
}

/// The standard library brings debug information with it, and only one of the two takes it out. What was measured until
/// then stays.
#[test]
fn a_run_ends_where_only_one_of_two_programs_can_be_debugged() {
    let without = "exec $rustc -C strip=debuginfo $all";
    let expected = "ori-debug is compared with rustc-debug, but only rustc-debug writes debug information";
    let (_project, wanted) = project("unlike", without);
    let refused = run(&wanted, &mut |_| {}).unwrap_err().to_string();
    assert!(refused.starts_with("nothing was measured:\nown/abc-problem: ") && refused.contains(expected), "{refused}");

    let (_project, mut wanted) =
        project("unlike-later", &format!("grep -q exit $source && {without}\nexec $rustc $all"));
    wanted.only.clear();
    let mut said = vec![];
    let Ran { records, failed } = run(&wanted, &mut |line| said.push(line.to_string())).unwrap();
    assert!(failed.len() == 1 && failed[0].starts_with("a+b-2: ") && failed[0].contains(expected), "{failed:?}");
    assert_eq!(programs(&records), ["own/abc-problem", "own/large", "a+b-1"], "{said:?}");
    assert!(the_run(&records).partial);
}

/// A factor looks better than it is as long as nobody says what one of the two compilers has not done at all.
#[test]
fn a_run_ends_where_a_note_does_not_name_a_step_that_is_left_out() {
    let without = "$rustc $all 2> said; status=$?; grep -v MIR_borrow_checking said >&2; exit $status";
    let (project, mut wanted) = project("left-out", without);
    wanted.only = vec!["own/abc".into()];
    // Nobody has to say anything about a step that neither of the two takes.
    let steps = "\n[[step]]\nid = \"none\"\ntitle = \"what nobody does\"\npasses = [\"no_such_pass\"]\n";
    project.scratch.file("benchmarks/metrics.toml", &(project.scratch.read("benchmarks/metrics.toml") + steps));
    let expected = "ori-debug has no time for borrow checking, which rustc-debug has, and its note does not say so";
    let refused = run(&wanted, &mut |_| {}).unwrap_err().to_string();
    assert!(refused.starts_with("nothing was measured:\nown/abc-problem: ") && refused.contains(expected), "{refused}");
    let builds = project.scratch.read("benchmarks/builds.toml");
    let named = builds.replace("It is a stand-in.", "It is a stand-in and leaves out borrow checking.");
    project.scratch.file("benchmarks/builds.toml", &named);
    assert_eq!(run(&wanted, &mut |_| {}).unwrap().failed, [""; 0]);

    // One that tells nothing about its steps has not said that it leaves one out.
    project.scratch.file("benchmarks/builds.toml", &builds);
    let silent = project.scratch.read("ori.sh").replace("grep -v MIR_borrow_checking", "grep -v '^time: '");
    project.scratch.file("ori.sh", &silent);
    assert_eq!(run(&wanted, &mut |_| {}).unwrap().failed, [""; 0]);
}

/// Calls this crate's program in the project, as a person would.
fn call(project: &Project, words: &[&str]) -> (bool, String) {
    call_by(project, Command::new(RUNNER), words)
}

fn call_by(project: &Project, mut command: Command, words: &[&str]) -> (bool, String) {
    let toolchain = toolchain();
    command.args(words).args(["--toolchain", toolchain.to_str().unwrap()]);
    if words[0] != "try" {
        command.args(["--ori", "ori.sh"]);
    }
    let scratch = &project.scratch.path;
    let stand_ins = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/stand_ins/elsewhere:/usr/bin");
    command.env("PATH", stand_ins).env("ELSEWHERE", scratch.join("elsewhere")).env("XDG_RUNTIME_DIR", scratch);
    let output = command.current_dir(scratch).output().unwrap();
    let said = [output.stdout, output.stderr].map(|words| String::from_utf8(words).unwrap()).join("\n");
    (output.status.success(), said)
}

/// Everything is brought there, measured there and fetched from there, and nothing stays.
#[test]
fn a_run_on_another_machine_leaves_nothing_there() {
    let (project, _) = project("elsewhere", "exec $rustc $all");
    let scratch = &project.scratch;
    let settings = scratch.read("benchmarks/settings.toml");
    scratch.file(
        "benchmarks/settings.toml",
        &settings.replace("elsewhere.folder = \"none\"", "elsewhere.folder = \"there\""),
    );
    scratch.file("elsewhere/kept", "This was here before.\n");
    let words = ["run", "own/abc", "a+b", "--on", "host.invalid", "--commit", "c0ffee", "--out", "records.jsonl"];
    let (is_good, said) = call(&project, &words);
    assert!(is_good && said.contains("the middle of 3 programs"), "{said}");
    let records = records::from_lines(&scratch.read("records.jsonl")).unwrap();
    assert!(records.iter().any(|record| matches!(record, Record::Run(run) if run.commit == "c0ffee")));
    assert_eq!(scratch.read("elsewhere.hosts"), "host.invalid\n");
    let left = |folder: &str| {
        let entries = std::fs::read_dir(scratch.path.join(folder)).unwrap();
        entries.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect::<Vec<_>>()
    };
    assert_eq!((left("elsewhere"), left(".local")), (vec!["kept".to_string()], vec![]));

    // Another run would lose everything.
    scratch.file("elsewhere/there/records.jsonl", "");
    let used = File::open(scratch.path.join("elsewhere/there")).unwrap();
    flock(&used, FlockOperation::LockExclusive).unwrap();
    let (is_good, said) = call(&project, &words);
    assert!(!is_good && said.contains("another run is using the folder there"), "{said}");
    assert_eq!(left("elsewhere/there"), ["records.jsonl"]);
    drop(used);
    // One that was ended has only left things behind.
    let (is_good, said) = call(&project, &words);
    assert!(is_good, "{said}");
    assert_eq!(left("elsewhere"), ["kept"]);

    // A name could smuggle in a command, or lead out of the home folder.
    for host in ["-oProxyCommand=x", "a b", "a;b", ""] {
        let (is_good, said) =
            call(&project, &["run", "own/abc", "--on", host, "--commit", "x", "--out", "records.jsonl"]);
        assert!(!is_good && said.contains("is no place to run anything"), "{said}");
    }
}

/// Ends the runner while it measures the program that means to fail: it has started the launcher, and that this script.
const ENDED: &str = "grep -q exit $source && kill -KILL $(cut -d' ' -f4 /proc/$PPID/stat)\nexec $rustc $all";

/// Others get their turn after each round.
fn with_short_turns(project: &Project) {
    let settings = project.scratch.read("benchmarks/settings.toml");
    let settings = settings.replace("turn_seconds = 60", "turn_seconds = 0");
    project.scratch.file("benchmarks/settings.toml", &settings.replace("\"none\"\nlarge", "\"there\"\nlarge"));
}

/// What was measured before the runner was ended, as a run that can be loaded.
fn assert_is_cut_short(text: &str) {
    let records = records::from_lines(text).unwrap();
    assert_in_order(&records);
    assert_eq!(programs(&records), ["own/abc-problem", "own/large", "a+b-1"]);
    assert!(the_run(&records).partial);
    let results = records.iter().filter(|record| matches!(record, Record::Result(_))).count();
    assert!(results > 100, "{results}");
}

#[test]
fn what_a_run_has_measured_stays_when_something_ends_it() {
    let (project, _) = project("ended", ENDED);
    with_short_turns(&project);
    let (is_good, said) = call(&project, &["run", "--commit", "c0ffee", "--out", "records.jsonl"]);
    assert!(!is_good && said.contains("own/abc-problem ") && !said.contains("the middle of"), "{said}");
    assert_is_cut_short(&project.scratch.read("records.jsonl"));
    assert!(!project.scratch.path.join("records.jsonl.new").exists());
}

#[test]
fn a_run_that_fails_before_measuring_reports_why_and_leaves_nothing_there() {
    let (project, _) = project("early-end", FAITHFUL);
    with_short_turns(&project);
    let scratch = &project.scratch;
    // With nothing to save there is no need for a temporary file, whose name would be too long.
    let out = "x".repeat(255);
    let words = ["run", "zebra", "--on", "host.invalid", "--commit", "c0ffee", "--out", &out];
    let refused = |why: &str| {
        let (is_good, said) = call(&project, &words);
        assert!(!is_good && said.contains(why), "{said}");
        assert!(said.contains("the run on host.invalid failed: exit status: 1"), "{said}");
        assert!(!said.contains("ssh failed") && !said.contains("cat:"), "{said}");
        assert_eq!(scratch.read(&out), "");
        assert!(!scratch.path.join("elsewhere/there").exists());
    };
    // The runner opens its output before looking for the requested program.
    let there = scratch.path.join("elsewhere");
    std::fs::create_dir(&there).unwrap();
    refused("there is no program like zebra");

    // It refuses a debug compiler before it even creates the file.
    std::fs::rename(&there, scratch.path.join("debug")).unwrap();
    std::os::unix::fs::symlink("debug", &there).unwrap();
    refused("is a debug build");
}

/// The first file fits, but there is no room in its name for the suffix of a replacement.
#[test]
fn a_failed_save_here_leaves_the_run_there_even_while_connected() {
    let (project, _) = project("no-room", FAITHFUL);
    with_short_turns(&project);
    let scratch = &project.scratch;
    std::fs::create_dir(scratch.path.join("elsewhere")).unwrap();
    let long = "x".repeat(255);
    let words = ["run", "own/abc", "--on", "host.invalid", "--commit", "c0ffee", "--out", &long];
    let (is_good, said) = call(&project, &words);
    assert!(!is_good && said.contains("cannot write"), "{said}");
    assert_eq!(scratch.read(&long), "");
    let left = scratch.read("elsewhere/there/records.jsonl");
    let records = records::from_lines(&left).unwrap();
    assert!(records.iter().any(|record| matches!(record, Record::Result(_))));
    assert!(scratch.path.join("elsewhere/there/benchmarks-runner").is_file());

    // A failed recovery must leave both the earlier run and a neighbour of the output alone.
    let beside = format!("records-{}.jsonl", the_run(&records).id.as_str());
    scratch.file(&beside, "somebody else's file");
    let words = ["run", "echo", "--on", "host.invalid", "--commit", "c0ffee", "--out", "records.jsonl"];
    let (is_good, said) = call(&project, &words);
    assert!(!is_good && said.contains(&beside), "{said}");
    assert_eq!(scratch.read(&beside), "somebody else's file");
    assert_eq!(scratch.read("elsewhere/there/records.jsonl"), left);
}

/// The connection breaks at the same moment.
#[test]
fn what_a_run_elsewhere_has_measured_is_fetched_before_the_next_one() {
    let (project, _) =
        project("broken", &format!("grep -q exit $source && touch ../../../../../elsewhere.broken\n{ENDED}"));
    with_short_turns(&project);
    let scratch = &project.scratch;
    std::fs::create_dir(scratch.path.join("elsewhere")).unwrap();
    let words = ["run", "--on", "host.invalid", "--commit", "c0ffee", "--out", "records.jsonl"];
    let (is_good, said) = call(&project, &words);
    assert!(!is_good && said.contains("ssh failed"), "{said}");
    assert_eq!(scratch.read("records.jsonl"), "", "nobody could fetch it");

    std::fs::remove_file(scratch.path.join("elsewhere.broken")).unwrap();
    let left = scratch.read("elsewhere/there/records.jsonl");
    scratch.file("ori.sh", &scratch.read("ori.sh").replace("grep -q exit $source", "false"));
    let (is_good, said) = call(&project, &words);
    let run = the_run(&records::from_lines(&left).unwrap()).id.clone();
    let beside = format!("records-{}.jsonl", run.as_str());
    assert!(is_good && said.contains("an earlier run there was cut short") && said.contains(&beside), "{said}");
    assert_eq!(scratch.read(&beside), left);
    assert_is_cut_short(&left);
    let complete = records::from_lines(&scratch.read("records.jsonl")).unwrap();
    assert_eq!(programs(&complete).len(), 5);
    assert!(!the_run(&complete).partial);
}

#[test]
fn the_commands_do_what_they_say() {
    let (project, _) = project("commands", "exec $rustc $all");
    // A run that somebody ended has left this. No process can have a number as large as that.
    project.scratch.file(".local/benchmarks-run-4294967295/work/program.rs", "");
    let (is_good, said) = call(&project, &["check", "a+b", "echo", "own/abc"]);
    assert!(
        is_good && said.contains("possible      own/abc-problem ") && said.contains("no reference  echo "),
        "{said}"
    );
    assert!(said.contains("    3 possible\n") && said.contains("    1 no reference\n"), "{said}");

    let (is_good, said) = call(&project, &["run", "own/abc", "--commit", "c0ffee", "--out", "records.jsonl"]);
    assert!(is_good && said.contains("the middle of 1 programs"), "{said}");
    assert!(records::from_lines(&project.scratch.read("records.jsonl")).unwrap().len() > 100);
    // Nobody could tell later what was measured.
    let (is_good, said) = call(&project, &["run", "own/abc"]);
    assert!(!is_good && said.contains("say with --commit"), "{said}");
    let (is_good, said) = call(&project, &["run", "own/abc", "--commit", "x", "--out", "none/records.jsonl"]);
    assert!(!is_good && said.contains("cannot write"), "{said}");

    project.scratch.file("ori.sh", &project.scratch.read("ori.sh").replace("exec $rustc $all", "with s/6/7/"));
    let (is_good, said) = call(&project, &["check", "own/abc"]);
    let wrong = "ori-debug: line 1 of its output is `49`, and rustc's is `42`";
    assert!(!is_good && said.contains("differs       own/abc-problem ") && said.contains(wrong), "{said}");
    let left: Vec<_> = std::fs::read_dir(project.scratch.path.join(".local"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

/// Whatever Python starts does not hear from the system that a file has grown too large.
#[test]
fn a_program_that_writes_too_much_is_ended_whoever_has_started_this() {
    let (project, _) = project("too-much", FAITHFUL);
    let endless = OWN.replace("shared::number(6 * 7);", "loop {\n        shared::number(6 * 7);\n    }");
    project.scratch.file("benchmarks/own/abc-problem.rs", &endless);
    let mut command = Command::new("env");
    command.args(["--ignore-signal=XFSZ", RUNNER]);
    let (_, said) = call_by(&project, command, &["check", "own/abc"]);
    assert!(said.contains("no reference  own/abc-problem ") && said.contains("it writes more than it may"), "{said}");
}

/// What another rustc has said about the published programs is not taken for true.
#[test]
fn a_new_rustc_has_to_try_the_published_programs_again() {
    let (project, _) = project("renewed", FAITHFUL);
    project.scratch.file("benchmarks/published/tried.toml", &tried("1.0.0 (long ago)"));
    let old = format!("were tried with rustc 1.0.0 (long ago), and this one is {}. Run `benchmarks try`", rustc());
    for words in [&["check", "echo"][..], &["run", "own/abc", "--commit", "c0ffee", "--out", "records.jsonl"]] {
        let (is_good, said) = call(&project, words);
        assert!(!is_good && said.contains(&old), "{said}");
    }
    let (is_good, said) = call(&project, &["try"]);
    assert!(is_good && said.contains("tried 3 programs, and 1 of them cannot be compared"), "{said}");
    let (is_good, said) = call(&project, &["check", "echo"]);
    assert!(is_good && said.contains("can't find crate for `elsewhere`"), "{said}");
}

fn copy(wanted: &Wanted) -> Wanted {
    Wanted {
        folder: wanted.folder.clone(),
        place: wanted.place.clone(),
        launcher: wanted.launcher.clone(),
        toolchain: wanted.toolchain.clone(),
        ori: Ori::Given("/none".into()),
        commit: wanted.commit.clone(),
        only: wanted.only.clone(),
        scratch: wanted.scratch.clone(),
        lock: wanted.lock.clone(),
        out: wanted.out.clone(),
    }
}
