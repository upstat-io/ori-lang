//! How many threads a program is said to have had at once.

use std::process::Command;

use benchmarks::launch::{Limits, Order, Way};
use benchmarks::outcome::End;
use benchmarks::process::Launcher;
use benchmarks::threads::THREADS;

use crate::place::{RUNNER, Scratch};

/// Does what it is told, with so many threads: to have them together, one by one, in another process, or one by one where
/// a single processor has to take note of all of them.
const PROGRAM: &str = r#"
use std::process::Command;
use std::sync::Barrier;

unsafe extern "C" {
    safe fn sched_getcpu() -> i32;
    fn sched_setaffinity(process: i32, size: usize, processors: *const [u64; 16]) -> i32;
}

fn together(threads: usize) {
    let all_are_there = Barrier::new(threads + 1);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| all_are_there.wait());
        }
        all_are_there.wait();
    });
}

fn one_by_one(threads: usize) {
    for _ in 0..threads {
        std::thread::spawn(|| {}).join().unwrap();
    }
}

fn on_one_processor() {
    let processor = sched_getcpu() as usize;
    let mut processors = [0; 16];
    processors[processor / 64] = 1 << (processor % 64);
    assert_eq!(unsafe { sched_setaffinity(0, 128, &processors) }, 0);
}

fn main() {
    let words: Vec<String> = std::env::args().collect();
    for told in words[1..].chunks(2) {
        let threads = told[1].parse().unwrap();
        match told[0].as_str() {
            "together" => together(threads),
            "one-by-one" => one_by_one(threads),
            "elsewhere" => {
                let status = Command::new(&words[0]).args(["together", &told[1]]).status().unwrap();
                assert!(status.success());
            }
            "on-one-processor" => {
                on_one_processor();
                one_by_one(threads);
            }
            other => panic!("nobody knows what {other} is"),
        }
    }
}
"#;

const LIMITS: Limits = Limits { seconds: 60, processor_seconds: 60, memory_mib: 4096, file_mib: 1, processes: None };

#[test]
fn threads_count_that_the_program_itself_has_at_the_same_time() {
    let scratch = Scratch::new("threads");
    let program = scratch.program("program", PROGRAM);
    let launcher = Launcher { program: RUNNER.into(), folder: scratch.path.clone() };
    let most = |told: &str| {
        let order = Order { limits: LIMITS, way: Way::Count(vec![THREADS.to_string()]) };
        let words: Vec<String> = told.split_whitespace().map(str::to_string).collect();
        let report = launcher.run(Command::new(RUNNER), &program, &words, &order).unwrap().report.unwrap();
        assert_eq!(report.end, End::Exit(0), "{told}");
        report.figures.get(THREADS).copied()
    };
    // Not every machine tells that.
    if most("together 0").is_none() {
        return;
    }
    assert_eq!(most("together 0"), Some(1.0));
    assert_eq!(most("together 5"), Some(6.0));
    assert_eq!(most("together 5 elsewhere 9"), Some(6.0));
    // One that has ended can still be on its way out when the next one begins.
    let one_by_one = most("one-by-one 100");
    assert!(one_by_one >= Some(2.0) && one_by_one < Some(20.0), "{one_by_one:?}");
    // There is no room for so much, and a part of it would be a wrong figure.
    assert_eq!(most("on-one-processor 1000"), None);
}
