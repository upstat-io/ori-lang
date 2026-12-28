//! A compiler that stays after its first build: what is measured of it, and what it may do wrong.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use benchmarks::launch::{Limits, Order, Way};
use benchmarks::measure::Measured;
use benchmarks::outcome::{End, Report};
use benchmarks::process::{Launcher, Ran};
use benchmarks::records::{BuildId, MetricId, Record, State};
use benchmarks::run::run;
use benchmarks::stay::Turn;

use crate::place::{Project, RUNNER, Scratch, at_once, program};
use crate::whole::around;

const PROGRAM: &str = "fn helper(n: u32) -> u32 { n * 2 }\nfn middle(n: u32) -> u32 { helper(n) + 40 }\nfn main() { println!(\"{}\", middle(1)); }\n";

/// A stand-in that starts anew does all as rustc does. One that stays has this to say about each of its builds, where
/// `$builds` is how many there were before it.
fn script(build: &str) -> String {
    format!(
        r#"
case "$all" in *--stay*) ;; *) exec $rustc $all;; esac
all=$(echo "$all" | sed 's/ --stay//')
builds=0
once() {{
{build}
}}
answer() {{ if once; then echo built all; status=0; else echo failed; status=1; fi; }}
answer
while read -r line; do builds=$((builds + 1)); answer; done
exit $status"#
    )
}

fn project(name: &str, build: &str) -> Project {
    Project::new(name, &script(build), str::to_string).with_one_that_stays()
}

fn measure(project: &Project) -> Measured {
    project.bench().measure(&program(PROGRAM), at_once).unwrap()
}

/// Has nothing to do in its second build. Of its steps it only tells the time for the types, which takes a millisecond more
/// in each build.
const TELLING: &str = r#"
case "$all" in *time-passes*) echo "time: {\"pass\":\"type_check_crate\",\"time\":0.00$((builds + 1))}" >&2;; esac
[ $builds = 1 ] || $rustc $(echo "$all" | sed 's/-Z time-passes-format=json//; s/-Z time-passes//')
"#;

/// The first build and its program at work have been measured already with the one that starts anew.
#[test]
fn what_follows_the_first_build_is_measured_and_its_program() {
    let measured = measure(&project("stays", TELLING));
    assert_eq!((measured.state, measured.missing, measured.rounds), (State::Possible, vec![], 2));
    let [anew, stays] = ["ori-debug", "ori-stays"].map(|build| &measured.samples[&BuildId::from(build)]);
    // Whether both programs are the same is known only once.
    let is_complete = |(id, samples): (&MetricId, &Vec<f64>)| samples.len() == 2 || id.as_str() == "program.same";
    assert!(stays.iter().all(is_complete), "{stays:?}");
    // Not every machine counts these.
    let (counted, others): (Vec<&str>, Vec<&str>) =
        stays.keys().map(MetricId::as_str).partition(|id| id.ends_with(".instructions"));
    let is_counted = anew.contains_key(&"compile.again.instructions".into());
    assert_eq!(counted.len(), if is_counted { 2 } else { 0 }, "{counted:?}");
    let expected = [
        "compile.again.clock",
        "compile.again.memory",
        "compile.again.processor",
        "compile.changed.clock",
        "compile.changed.everything-else",
        "compile.changed.memory",
        "compile.changed.processor",
        "compile.changed.types",
        "program.code",
        "program.data",
        "program.debug",
        "program.same",
        "program.size",
    ];
    assert_eq!(others, expected);
    assert_eq!(stays[&"compile.changed.types".into()], [3.0, 3.0]);
    let [again, changed] = ["again", "changed"].map(|build| &stays[&format!("compile.{build}.processor").into()]);
    assert!(again.iter().zip(changed).all(|(again, changed)| 0.0 < *again && *again < changed / 2.0), "{stays:?}");
}

/// From the table to the records.
#[test]
fn a_run_says_how_one_that_stays_was_called() {
    let (_project, mut wanted) = around(project("stays-run", "$rustc $all"));
    wanted.only = vec!["own/abc".into()];
    let ran = run(&wanted, &mut |_| {}).unwrap();
    assert_eq!(ran.failed, [""; 0]);
    let mut called = vec![];
    let mut measured = BTreeSet::new();
    for record in &ran.records {
        match record {
            Record::Build(build) if build.id == "ori-stays".into() => called.push(build.flags[2..].join(" ")),
            Record::Result(result) if result.build == "ori-stays".into() => {
                measured.extend(result.metric.as_str().rsplit_once('.').map(|(what, _)| what));
            }
            _ => {}
        }
    }
    assert_eq!(called, ["-C panic=abort --stay"]);
    assert_eq!(measured, ["compile.again", "compile.changed", "compile.changed-beside", "program"].into());
}

/// Writes down what each build finds, and puts its program into the file that is there already, as one does that changes
/// only a part of it.
const DIARY: &str = r#"
case "$all" in *time-passes*) steps=steps;; *) steps=quiet;; esac
folder=${output%/*}
echo $builds $steps "$(ls $folder | tr '\n' ' ')" "$(cksum < $source | cut -d' ' -f1)" >> diary
[ $builds = 0 ] && rm -f first
[ $builds = 0 ] || [ $output -ef first ] || return 1
$rustc $(echo "$all" | sed 's!/out/program!/new!') && cat new > $output && chmod +x $output || return 1
[ $builds = 0 ] && ln $output first
return 0
"#;

#[test]
fn every_series_begins_with_a_new_process_and_an_empty_folder() {
    let project = project("stays-diary", DIARY);
    let measured = measure(&project);
    assert_eq!((measured.state, measured.missing), (State::Possible, vec![]));
    let diary = project.scratch.read("work/diary");
    let lines: Vec<Vec<&str>> = diary.lines().map(|line| line.split_whitespace().collect()).collect();
    let before = *lines[0].last().unwrap();
    let after = *lines.iter().filter_map(|line| line.last()).find(|source| **source != before).expect("it changes");
    let series =
        |steps| [vec!["0", steps, before], vec!["1", steps, "program", before], vec!["2", steps, "program", after]];
    let round = [series("quiet"), series("steps")].concat();
    assert_eq!(lines, [round.clone(), round].concat());
}

/// Whichever of the builds goes wrong: the program does not count as possible, and there are no figures of this compiler.
/// What it said before that has nothing to do with it.
#[test]
fn whatever_goes_wrong_is_noticed() {
    let when = |at: usize, what: &str| {
        format!("echo \"build $builds\" >&2; [ $builds = {at} ] && {{ {what}; return; }}; $rustc $all")
    };
    let error =
        |what: &str| format!(r#"echo '{{"message":"ori does not support {what} yet","level":"error"}}' >&2; false"#);
    let again = |what: &str| format!("ori-stays, when it builds again: {what}");
    let no_build = |what: &str| again(&format!("it does not build: {what}"));
    let old = "line 1 of its output is `42`, and rustc's is `43`";
    let cases = [
        (
            "first",
            when(0, "(with s/40/50/)"),
            "ori-stays: line 1 of its output is `52`, and rustc's is `42`".to_string(),
        ),
        ("asleep", "[ $builds != 0 ] || $rustc $all".to_string(), again(old)),
        ("back", when(1, &error("arrays")), no_build("arrays")),
        ("changed", when(2, &error("arrays")), no_build("arrays")),
        ("crash", when(2, "kill -SEGV $$"), no_build("the compiler was stopped by signal 11: build 2")),
        ("gone", when(2, "exit 0"), no_build("the compiler wrote no program")),
        ("nothing", when(2, "rm $output"), no_build("the compiler wrote no program")),
        ("end", when(2, "$rustc $all; trap 'exit 3' EXIT"), no_build("the compiler ended with 3")),
    ];
    std::thread::scope(|scope| {
        for (name, build, wrong) in cases {
            scope.spawn(move || {
                let measured = measure(&project(&format!("stays-{name}"), &build));
                assert_eq!((measured.state, measured.missing), (State::Differs, vec![wrong]), "{name}");
                let builds: Vec<_> = measured.samples.keys().map(BuildId::as_str).collect();
                assert_eq!(builds, ["ori-debug", "rustc-debug"], "{name}");
            });
        }
    });
}

#[test]
fn one_that_refuses_at_once_or_cannot_stay_makes_it_not_possible_yet() {
    let build = r#"echo '{"message":"ori does not support staying yet","level":"error"}' >&2; exit 1"#;
    let project = project("stays-refusal", build);
    assert_eq!(project.bench().check(&program(PROGRAM)).unwrap(), (State::NotYet, vec!["staying".to_string()]));
    assert_eq!(measure(&project).state, State::NotYet);
}

#[test]
fn a_check_also_looks_at_the_one_that_stays() {
    let project = project("stays-check", "(with s/40/50/)");
    let wrong = "ori-stays: line 1 of its output is `52`, and rustc's is `42`".to_string();
    assert_eq!(project.bench().check(&program(PROGRAM)).unwrap(), (State::Differs, vec![wrong]));
}

#[test]
fn what_cannot_be_built_anew_is_not_tried_with_one_that_stays() {
    let refuse = r#"echo '{"message":"ori does not support arrays yet","level":"error"}' >&2; exit 1"#;
    let script = format!("case \"$all\" in *--stay*) echo x >> tried;; esac\n{refuse}");
    let project = Project::new("stays-less", &script, str::to_string).with_one_that_stays();
    for (state, missing) in [
        project.bench().check(&program(PROGRAM)).unwrap(),
        project.bench().measure(&program(PROGRAM), at_once).map(|measured| (measured.state, measured.missing)).unwrap(),
    ] {
        assert_eq!((state, missing), (State::NotYet, vec!["arrays".to_string()]));
        assert!(!project.scratch.path.join("work/tried").exists());
    }
}

/// Only the clock can end one that never answers, or one that has answered and does not end.
#[test]
fn one_that_hangs_ends_by_the_clock() {
    std::thread::scope(|scope| {
        for (name, build) in [
            ("answer", "[ $builds = 0 ] || kill -STOP $$; $rustc $all"),
            ("end", "$rustc $all; trap 'kill -STOP $$' EXIT"),
        ] {
            scope.spawn(move || {
                let project = Project::in_a_hurry(&format!("stays-no-{name}"), &script(build), 3).with_one_that_stays();
                let begin = Instant::now();
                let wrong = "ori-stays, when it builds again: it does not build: the compiler did not come to an end";
                let checked = project.bench().check(&program("fn main() {}")).unwrap();
                assert_eq!(checked, (State::Differs, vec![wrong.to_string()]), "{name}");
                assert!(begin.elapsed().as_secs() >= 3, "{name}");
            });
        }
    });
}

/// Works hard in its first build and does something else in each of the others.
const HARD: &str = r#"
use std::io::BufRead;

/// Keeps a processor busy for so many milliseconds, however much else the machine has to do.
fn work(milliseconds: u64) {
    let spent = || {
        let times = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap();
        times.split(' ').next().unwrap().parse::<u64>().unwrap() / 1_000_000
    };
    let end = spent() + milliseconds;
    while spent() < end {
        for n in 0..100_000 { std::hint::black_box(n); }
    }
}

fn hold(mib: usize) {
    std::hint::black_box(vec![1_u8; mib << 20]);
}

unsafe extern "C" { safe fn prctl(option: i32, value: u64) -> i32; }

fn main() {
    if std::env::args().nth(1).is_some() {
        return work(100);
    }
    let builds: [fn(); 7] = [
        || { eprintln!("four"); work(400); hold(150) },
        || {},
        || hold(50),
        || std::thread::spawn(|| work(100)).join().unwrap(),
        || {
            let itself = std::env::current_exe().unwrap();
            assert!(std::process::Command::new(itself).arg("child").status().unwrap().success());
            eprintln!("six");
        },
        // From now on, only the system itself may look into it.
        || assert_eq!(prctl(4, 0), 0),
        || {},
    ];
    let mut lines = std::io::stdin().lock().lines();
    for build in builds {
        build();
        println!("built it");
        if lines.next().is_none() { break; }
    }
    // More than fits into a pipe.
    print!("{}", "x".repeat(1 << 18));
}
"#;

const LIMITS: Limits = Limits { seconds: 60, processor_seconds: 60, memory_mib: 4096, file_mib: 1, processes: None };

fn launched(scratch: &Scratch, program: &Path, turns: usize) -> Ran {
    let turns = (0..turns).map(|_| Turn::default()).collect();
    // It makes no program, so its own takes the place of one.
    let way = Way::Stay { events: vec!["instructions".into()], made: program.to_path_buf(), turns };
    let order = Order { limits: LIMITS, way };
    let launcher = Launcher { program: RUNNER.into(), folder: scratch.path.clone() };
    launcher.run(Command::new(RUNNER), program, &[], &order).unwrap()
}

#[test]
fn each_build_has_only_what_it_took_itself() {
    let scratch = Scratch::new("stays-figures");
    let compiler = scratch.program("compiler", HARD);
    let begin = Instant::now();
    let ran = launched(&scratch, &compiler, 6);
    let whole = begin.elapsed().as_secs_f64() * 1e3;
    let Report { end, figures, answers } = ran.report.unwrap();
    assert_eq!((end, figures.len(), answers.len()), (End::Exit(0), 0, 7), "{}", String::from_utf8_lossy(&ran.err));
    assert!(answers.iter().all(|answer| answer.is_built));
    assert_eq!(answers.iter().map(|answer| answer.messages).collect::<Vec<_>>(), [5, 5, 5, 5, 9, 9, 9]);

    let all = |name: &str| answers.iter().map(|answer| answer.figures.get(name).copied()).collect::<Vec<_>>();
    // The parts cannot be longer than the whole.
    let clock = all("clock").into_iter().collect::<Option<Vec<f64>>>().unwrap();
    assert!(clock[0] >= 400.0 && clock[3] >= 100.0 && clock.iter().sum::<f64>() <= whole, "{clock:?} of {whole}");
    // Threads and processes of its own count as well. Where nothing is done, nothing of the builds before is there.
    let processor = all("processor").into_iter().collect::<Option<Vec<f64>>>().unwrap();
    let (busy, idle) = ([processor[0] - 300.0, processor[3], processor[4]], [processor[1], processor[5], processor[6]]);
    assert!(busy.iter().all(|ms| *ms >= 100.0) && idle.iter().all(|ms| *ms < 50.0), "{processor:?}");
    // It is the most that was there during this build, and not since the beginning. The system only knows it roughly.
    let mib = all("memory").into_iter().map(|bytes| bytes.map(|bytes| bytes / f64::from(1 << 20))).collect::<Vec<_>>();
    assert!(mib[0] >= Some(100.0) && mib[1] < Some(25.0) && mib[2] >= Some(25.0) && mib[2] < Some(100.0), "{mib:?}");
    assert!(mib[5].is_some() && mib[6].is_none(), "the last one cannot be found out: {mib:?}");
    // Not every machine counts them.
    let instructions = all("instructions");
    assert!(instructions.iter().all(Option::is_none) || instructions[1] < instructions[0].map(|n| n / 10.0));
}

#[test]
fn a_compiler_that_is_not_there_answers_nothing() {
    let scratch = Scratch::new("stays-nowhere");
    let ran = launched(&scratch, &scratch.path.join("none"), 2);
    let Report { end, answers, .. } = ran.report.unwrap();
    assert_eq!((end, answers), (End::NotStarted, vec![]));
}
