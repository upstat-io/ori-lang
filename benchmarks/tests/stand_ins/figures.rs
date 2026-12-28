//! Which programs are measured, what is measured of them, what stays missing, and what a build finds when it begins.

use std::collections::BTreeSet;
use std::time::Duration;

use benchmarks::measure::Measured;
use benchmarks::programs::Program;
use benchmarks::records::{BuildId, Samples, State, TaskId};
use benchmarks::tables::Step;
use benchmarks::threads::Threads;

use crate::place::{FAITHFUL, Project, at_once, program, toolchain};

const PROGRAM: &str = "fn helper(n: u32) -> u32 { n * 2 }\nfn middle(n: u32) -> u32 { helper(n) + 40 }\nfn main() { println!(\"{}\", middle(1)); }\n";

fn measure(project: &Project) -> Measured {
    let measured = project.bench().measure(&program(PROGRAM), at_once).unwrap();
    assert_eq!((measured.state, measured.missing.as_slice(), measured.rounds), (State::Possible, &[][..], 2));
    measured
}

fn of<'a>(measured: &'a Measured, build: &str) -> &'a Samples {
    &measured.samples[&BuildId::from(build)]
}

/// The metrics of the table that a build has no samples of.
fn missing(project: &Project, samples: &Samples) -> BTreeSet<String> {
    let metrics = project.tables.metrics.iter().filter(|metric| !samples.contains_key(&metric.id));
    metrics.map(|metric| metric.id.to_string()).collect()
}

/// What the processor or the system counts, which not every machine offers.
fn is_counted(id: &str) -> bool {
    ["instructions", "cycles", "branch-misses", "cache-misses", "threads"].iter().any(|counted| id.ends_with(counted))
}

/// A script that refuses the program with this error.
fn refusing(message: &str) -> String {
    format!(r#"echo '{{"message":"{message}","level":"error"}}' >&2; exit 1"#)
}

const LACKS_ARRAYS: &str = "ori does not support arrays yet";

/// The same program, which is known to be no reference for this reason.
fn unfit(reason: &str) -> Program {
    Program { unfit: vec![reason.to_string()], ..program(PROGRAM) }
}

/// The builds that have figures.
fn measured_builds(measured: &Measured) -> Vec<&str> {
    measured.samples.keys().map(BuildId::as_str).collect()
}

/// Its figures would stand for themselves, so rustc is not even called.
#[test]
fn nothing_is_measured_of_a_program_that_ori_cannot_build() {
    let mut project = Project::new("not-built", &refusing(LACKS_ARRAYS), str::to_string);
    let rustc = format!("echo called >> rustc-called; exec {}/bin/rustc \"$@\"", toolchain().display());
    let rustc = project.scratch.file("rustc.sh", &rustc).display().to_string();
    (project.tables.compilers[0].program, project.tables.compilers[0].arguments) = ("/bin/sh".into(), vec![rustc]);
    let bench = project.bench();
    let is_called = || project.scratch.path.join("work/rustc-called").exists();
    for (program, state, reason) in [
        (program(PROGRAM), State::NotYet, "arrays"),
        (unfit("it needs a network"), State::NoReference, "it needs a network"),
    ] {
        let expected = (state, vec![reason.to_string()]);
        let measured = bench.measure(&program, at_once).unwrap();
        assert_eq!((measured.rounds, measured.samples.len()), (0, 0));
        assert_eq!((measured.state, measured.missing), expected);
        assert_eq!(bench.check(&program).unwrap(), expected);
        assert!(!is_called(), "{state}");
    }
    assert_eq!((bench.unfit(&program(PROGRAM)).unwrap(), is_called()), (vec![], true));
}

/// What was found out earlier cannot keep a program out that ori can build by now.
#[test]
fn whatever_ori_builds_is_measured() {
    let project = Project::new("built", FAITHFUL, str::to_string);
    let program = unfit("it never ends");
    let measured = project.bench().measure(&program, at_once).unwrap();
    assert_eq!((measured.state, measured.rounds), (State::Possible, 2));
    assert_eq!(measured_builds(&measured), ["ori-debug", "rustc-debug"]);
    assert_eq!(project.bench().check(&program).unwrap(), (State::Possible, vec![]));
}

/// A program for a task is one of many, and a build for what stands alone passes it by.
#[test]
fn a_build_for_what_stands_alone_leaves_all_others_out() {
    let mut project = Project::new("alone", FAITHFUL, str::to_string);
    let mut second = project.tables.builds[1].clone();
    (second.id, second.alone) = ("ori-alone".into(), true);
    project.tables.builds.push(second);
    let bench = project.bench();
    let of_task = Program { task: Some("task".into()), ..program(PROGRAM) };
    for (program, expected) in
        [(program(PROGRAM), vec!["ori-alone", "ori-debug", "rustc-debug"]), (of_task, vec!["ori-debug", "rustc-debug"])]
    {
        let measured = bench.measure(&program, at_once).unwrap();
        assert_eq!((measured_builds(&measured), measured.state), (expected, State::Possible));
        assert_eq!(bench.check(&program).unwrap(), (State::Possible, vec![]));
    }
}

/// Whichever of them it is.
#[test]
fn a_program_is_measured_if_a_single_build_of_ori_gives_it() {
    std::thread::scope(|scope| {
        for (refused, gives) in [("level=1", "ori-second"), ("level=2", "ori-debug")] {
            scope.spawn(move || {
                let script = format!("case \"$all\" in *{refused}*) {};; esac\n{FAITHFUL}", refusing(LACKS_ARRAYS));
                let mut project = Project::new(&format!("single-{gives}"), &script, str::to_string);
                let mut second = project.tables.builds[1].clone();
                second.id = "ori-second".into();
                project.tables.builds.push(second);
                for (build, level) in project.tables.builds[1..].iter_mut().zip(1..) {
                    build.flags.extend(["-C".to_string(), format!("opt-level={level}")]);
                }
                let measured = project.bench().measure(&program(PROGRAM), at_once).unwrap();
                assert_eq!((measured.state, measured.rounds), (State::NotYet, 2));
                assert_eq!(measured_builds(&measured), [gives, "rustc-debug"]);
            });
        }
    });
}

/// Either the program is wrong or ori is, and rustc tells which.
#[test]
fn what_ori_has_against_a_program_is_put_to_rustc() {
    let project = Project::new("against", &refusing("mismatched types"), str::to_string);
    let measured = project.bench().measure(&program(PROGRAM), at_once).unwrap();
    let wrong = "ori-debug: it does not build: mismatched types".to_string();
    assert_eq!((measured.state, measured.missing.as_slice()), (State::Differs, [wrong].as_slice()));
    assert_eq!(measured_builds(&measured), ["rustc-debug"]);
    let measured = project.bench().measure(&program("fn main() { nowhere() }"), at_once).unwrap();
    let wrong = "cannot find function `nowhere` in this scope".to_string();
    assert_eq!((measured.state, measured.missing.as_slice()), (State::NoReference, [wrong].as_slice()));
    assert_eq!(measured_builds(&measured), [""; 0]);
}

#[test]
fn everything_in_the_table_is_measured() {
    let project = Project::new("everything", FAITHFUL, str::to_string);
    let measured = measure(&project);
    let without = |build: &str| {
        let all = missing(&project, of(&measured, build));
        all.into_iter().filter(|id| !is_counted(id)).collect::<Vec<_>>()
    };
    assert_eq!(without("rustc-debug"), [""; 0]);
    // The table names no flags for a cache there.
    assert_eq!(without("ori-debug"), ["compile.kept.cache"]);
    let rustc = of(&measured, "rustc-debug");
    for metric in &project.tables.metrics {
        let samples = rustc.get(&metric.id).map_or(&[][..], Vec::as_slice);
        // Every round gives a sample. Whether all of them gave the same bytes is known only at the end.
        let rounds = if metric.id.as_str() == "program.same" { 1 } else { 2 };
        assert!(
            samples.is_empty() && is_counted(metric.id.as_str()) || samples.len() == rounds,
            "{}: {samples:?}",
            metric.id
        );
    }
    // What can be counted for a build can be counted for a mere start as well.
    let is_there = |id: &str| rustc.contains_key(&id.into());
    assert_eq!(is_there("compile.start.instructions"), is_there("compile.clean.instructions"));
    for threads in ["compile.clean.threads", "compile.changed.threads"] {
        assert_eq!(is_there(threads), Threads::watch().is_some());
    }
    // Time passes for all of these, and they take room.
    for id in [
        "compile.clean.clock",
        "compile.changed.processor",
        "compile.start.clock",
        "run.start",
        "run.memory",
        "program.debug",
        "compile.kept.cache",
    ] {
        assert!(rustc[&id.into()].iter().all(|value| *value > 0.0), "{id}");
    }
}

/// It is enough after 60 seconds. What counts is how long the rounds are said to take, and not what passes between them.
#[test]
fn a_program_that_stands_for_itself_gets_more_rounds_unless_it_takes_long() {
    let cases = [("solves-a-task", 0, Some("a+b"), 2), ("stands-alone", 29, None, 3), ("takes-long", 30, None, 2)];
    std::thread::scope(|scope| {
        for (name, seconds, task, rounds) in cases {
            scope.spawn(move || {
                let more = |settings: &str| settings.replace("rounds_alone = 2", "rounds_alone = 3");
                let project = Project::new(name, FAITHFUL, more);
                let program = Program { task: task.map(TaskId::from), ..program(PROGRAM) };
                let each = Duration::from_secs(seconds);
                let measured = project.bench().measure(&program, |round| round().map(|()| each)).unwrap();
                assert_eq!((measured.rounds, measured.spent), (rounds, each * rounds as u32), "{name}");
            });
        }
    });
}

#[test]
fn what_a_compiler_does_not_tell_stays_missing() {
    let script = "exec $rustc $(echo $all | sed 's/-Z time-passes-format=json//; s/-Z time-passes//')";
    let project = Project::new("silent", script, str::to_string);
    let measured = measure(&project);
    let all = |steps: &[Step], beside: &str| -> Vec<String> {
        let of = |step: &Step| ["clean", "changed"].map(|build| format!("compile.{build}{beside}.{}", step.id));
        steps.iter().flat_map(of).collect()
    };
    let (steps, beside) = (all(&project.tables.steps, ""), all(&project.tables.beside, "-beside"));
    let expected: BTreeSet<String> =
        [steps, beside, vec!["compile.kept.cache".to_string()]].concat().into_iter().collect();
    let missing = missing(&project, of(&measured, "ori-debug"));
    assert_eq!(missing.into_iter().filter(|id| !is_counted(id)).collect::<BTreeSet<_>>(), expected);
}

/// Naming its passes makes a compiler slower, this one twice as slow. What they leave over is nevertheless a part of the
/// time that is shown. LLVM works beside them and takes nothing away from that. And it says nothing about a step in which
/// a pass was there more than once.
#[test]
fn the_steps_add_up_to_the_time_on_the_clock() {
    let script = r#"
case "$all" in *time-passes*) ;; *) exec $rustc $all;; esac
all=$(echo "$all" | sed 's/-Z time-passes-format=json//; s/-Z time-passes//')
$rustc $all && $rustc $all || exit 1
for pass in $PASSES; do echo "time: {\"pass\":\"$pass\",\"time\":0.002}" >&2; done"#;
    let steps = |name: &str, passes: &str| {
        let project = Project::new(name, &script.replace("$PASSES", passes), str::to_string);
        let measured = measure(&project);
        let samples = of(&measured, "ori-debug");
        ["clean", "changed"].map(|build| {
            let of = |step: &str| samples.get(&format!("compile.{build}.{step}").into()).cloned();
            let whole = of("clock").expect("it is always known");
            let llvm = samples.get(&format!("compile.{build}-beside.llvm").into());
            assert_eq!(llvm, passes.contains("LLVM").then_some(&vec![2.0; 2]));
            (whole, of("types"), of("checks"), of("everything-else"))
        })
    };
    let passes = "type_check_crate misc_checking_1 LLVM_passes misc_checking_3";
    for (whole, types, checks, others) in steps("adds-up", passes) {
        assert_eq!((types, checks), (Some(vec![2.0; 2]), Some(vec![4.0; 2])));
        assert_eq!(others.unwrap(), whole.iter().map(|whole| whole - 6.0).collect::<Vec<_>>());
    }
    for (_, types, checks, others) in steps("overlaps", "type_check_crate misc_checking_1 misc_checking_1") {
        assert_eq!((types, checks, others), (Some(vec![2.0; 2]), None, None));
    }
}

#[test]
fn a_start_that_goes_wrong_has_no_figures() {
    let project = Project::new("start", FAITHFUL, str::to_string);
    let script = project.scratch.read("ori.sh");
    project.scratch.file("ori.sh", &format!("[ \"$2\" = --version ] && exit 1\n{script}"));
    let measured = measure(&project);
    let missing = missing(&project, of(&measured, "ori-debug"));
    let expected = ["compile.kept.cache", "compile.start.clock", "compile.start.processor"];
    assert_eq!(missing.iter().filter(|id| !is_counted(id)).collect::<Vec<_>>(), expected);
}

/// That says something about the machine and nothing about the program.
#[test]
fn a_compiler_that_cannot_be_started_is_an_error() {
    let mut project = Project::new("not-there", FAITHFUL, str::to_string);
    let missing = project.scratch.path.join("no-compiler").to_string_lossy().into_owned();
    project.tables.compilers[1].program = missing.clone();
    let measured = project.bench().measure(&program(PROGRAM), at_once);
    let error = measured.err().expect("there is no such compiler").to_string();
    assert!(error.starts_with(&format!("cannot start {missing}: ")), "{error}");
}

#[test]
fn builds_that_give_other_bytes_are_noticed() {
    // What follows the end of a program does not matter to it.
    let script = "$rustc $all && date +%N >> $output";
    let project = Project::new("other-bytes", script, str::to_string);
    let measured = measure(&project);
    let same = |build: &str| of(&measured, build)[&"program.same".into()].clone();
    assert_eq!((same("rustc-debug"), same("ori-debug")), (vec![1.0], vec![0.0]));
}

/// Writes down for every build with which flags it was called, what it found, and what it was given.
const DIARY: &str = r#"
folder=${output%/*}
case "$all" in *incremental*) cache=cache;; *) cache=clean;; esac
case "$all" in *time-passes*) steps=steps;; *) steps=quiet;; esac
echo $cache $steps "$(ls $folder | tr '\n' ' ')" "$(cksum < $source)" >> diary
cat $source > source-$(cksum < $source | cut -d' ' -f1)
exec $rustc $all
"#;

#[test]
fn a_clean_build_starts_from_nothing_and_the_others_do_not() {
    let mut project = Project::new("diary", DIARY, str::to_string);
    project.tables.builds[1].cache = project.tables.builds[0].cache.clone();
    measure(&project);
    let diary = project.scratch.read("work/diary");
    let line = |line: &str| {
        let words: Vec<_> = line.split_whitespace().map(str::to_string).collect();
        let (found, source) = (words[2..words.len() - 2].join(" "), words[words.len() - 2].clone());
        (format!("{} {}", words[0], words[1]), found, source)
    };
    let lines: Vec<_> = diary.lines().map(line).collect();
    let before = lines[0].2.clone();
    let sources: BTreeSet<_> = lines.iter().map(|(_, _, source)| source.clone()).collect();
    let [after] = sources.iter().filter(|source| **source != before).collect::<Vec<_>>()[..] else { panic!("{diary}") };
    let first_try = ("clean quiet", "", &before);
    // The first build of rustc has already found out how the program can be changed.
    let round = [
        ("clean quiet", "", &before),
        ("clean steps", "", &before),
        ("cache quiet", "", &before),
        ("cache quiet", "cache program", &before),
        ("cache quiet", "cache program", after),
        ("cache steps", "cache program", &before),
    ];
    let expected: Vec<_> = [first_try]
        .iter()
        .chain(&round)
        .chain(&round)
        .map(|(how, found, source)| (how.to_string(), found.to_string(), source.to_string()))
        .collect();
    assert_eq!(lines, expected);

    let [before, after] = [&before, after].map(|source| project.scratch.read(&format!("work/source-{source}")));
    assert_eq!(before, PROGRAM);
    assert_eq!(after, PROGRAM.replace("helper(n) + 40", "helper(n) + 41"));
}

/// After the first try, every round has a clean build, one for the steps, a second one, one after a change, and one for its
/// steps. Whichever of them goes wrong, there are no figures, and neither is there anything of what went well before.
#[test]
fn a_compiler_that_stumbles_or_sleeps_later_on_gives_no_figures() {
    let stumbling = |at: usize| {
        format!("echo x >> count; [ $(wc -l < count) -lt {at} ] && exec $rustc $all; echo enough >&2; exit 1")
    };
    let old = "line 1 of its output is `42`, and rustc's is `43`".to_string();
    let refused = "it does not build: the compiler ended with 1: enough".to_string();
    let cases = [
        ("clean", stumbling(2), format!("ori-debug: {refused}")),
        ("steps", stumbling(3), format!("ori-debug: {refused}")),
        ("again", stumbling(4), format!("ori-debug, when it builds again: {refused}")),
        ("changed", stumbling(5), format!("ori-debug, when it builds again: {refused}")),
        ("back", stumbling(6), format!("ori-debug, when it builds again: {refused}")),
        ("round", stumbling(7), format!("ori-debug: {refused}")),
        ("asleep", "[ -e $output ] || exec $rustc $all".to_string(), format!("ori-debug, when it builds again: {old}")),
    ];
    std::thread::scope(|scope| {
        for (name, script, wrong) in cases {
            scope.spawn(move || {
                let project = Project::new(&format!("later-{name}"), &script, str::to_string);
                let measured = project.bench().measure(&program(PROGRAM), at_once).unwrap();
                assert_eq!(
                    (measured.state, measured.missing.as_slice()),
                    (State::Differs, [wrong].as_slice()),
                    "{name}"
                );
                assert_eq!(measured_builds(&measured), ["rustc-debug"], "{name}");
            });
        }
    });
}
