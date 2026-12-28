//! Taking turns with others who measure on the same machine.

use std::fs::File;
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use benchmarks::run::run;
use benchmarks::turns::Turn;
use rustix::fs::{FlockOperation, flock};

use crate::place::{FAITHFUL, Project, Scratch};
use crate::whole::around;

/// Somebody else who measures, and who waits for their turn when this comes back. It is a single process, which does this
/// in the folder of the lock. It holds the lock as its file 3.
fn waiting(lock: &Path, what: &str) -> Child {
    let mut command = Command::new("flock");
    command.arg("--no-fork").arg(lock).args(["sh", "-c", what]).current_dir(lock.parent().unwrap());
    let mut other = command.stdin(Stdio::piped()).spawn().unwrap();
    while !is_in_line(lock, other.id()) {
        assert!(other.try_wait().unwrap().is_none(), "it has not waited");
        std::thread::yield_now();
    }
    other
}

/// Whether everybody can see that a process waits for the lock.
fn is_in_line(lock: &Path, process: u32) -> bool {
    let (process, file) = (process.to_string(), format!(":{}", lock.metadata().unwrap().ino()));
    let waits = |line: &str| {
        let words: Vec<&str> = line.split_whitespace().collect();
        matches!(words[..], [_, "->", "FLOCK", _, _, pid, place, ..] if pid == process && place.ends_with(&file))
    };
    std::fs::read_to_string("/proc/locks").unwrap().lines().any(waits)
}

fn is_free(lock: &Path) -> bool {
    Command::new("flock").arg("--nonblock").arg(lock).arg("true").status().unwrap().success()
}

#[test]
fn a_failed_save_ends_the_run_without_blaming_the_next_program() {
    let short = |settings: &str| settings.replace("turn_seconds = 60", "turn_seconds = 0");
    let (_project, mut wanted) = around(Project::new("cannot-save", FAITHFUL, short));
    wanted.only.clear();
    let mut said = vec![];
    let error = run(&wanted, &mut |line| {
        if line.contains(" own/abc-problem ") {
            std::fs::create_dir(&wanted.out).unwrap();
        }
        said.push(line.to_string());
    })
    .unwrap_err();
    assert_eq!(error.to_string(), format!("cannot write {}", wanted.out.display()));
    assert!(said.iter().any(|line| line.contains(" own/abc-problem ")), "{said:?}");
    assert!(!said.iter().any(|line| line.contains("cannot be measured") || line.contains("2/5")), "{said:?}");
    assert!(!wanted.scratch.exists() && !wanted.out.with_added_extension("new").exists());
    assert!(is_free(&wanted.lock));
}

#[test]
fn whoever_has_been_waiting_comes_first_once_a_turn_is_over() {
    let scratch = Scratch::new("turns");
    let lock = scratch.path.join("lock");
    let mut said = vec![];
    let mut say = |line: &str| said.push(line.to_string());

    let mut turn = Turn::new(&lock, Duration::from_secs(3600));
    turn.go_on(&mut say).unwrap();
    assert!(!is_free(&lock));
    let mut other = waiting(&lock, "echo other >> order");
    turn.go_on(&mut say).unwrap();
    assert!(!scratch.path.join("order").exists() && !is_free(&lock));
    drop(turn);
    assert!(other.wait().unwrap().success());

    let mut turn = Turn::new(&lock, Duration::ZERO);
    for others in 2..6 {
        turn.go_on(&mut say).unwrap();
        let mut other = waiting(&lock, "echo other >> order");
        turn.go_on(&mut say).unwrap();
        assert_eq!(scratch.read("order").lines().count(), others);
        assert!(!is_free(&lock));
        assert!(other.wait().unwrap().success());
    }
    // A child that another test is just about to start may hold on to the lock for a moment, which is said as well.
    let handed_over = "others have been waiting to measure on this machine, so they come first";
    assert_eq!(said.iter().filter(|line| *line == handed_over).count(), 4, "{said:?}");
}

/// The first of the others measures until it is given a line, and then does something else until there can be no more. The
/// second one comes while the first one measures.
#[test]
fn others_come_first_only_once_and_nobody_waits_for_what_they_do_later() {
    let scratch = Scratch::new("in-line");
    let lock = scratch.path.join("lock");
    let mut turn = Turn::new(&lock, Duration::ZERO);
    turn.go_on(&mut |_| {}).unwrap();
    let mut first = waiting(&lock, "echo first >> order; read -r line; exec 3>&-; read -r line");
    let mut input = first.stdin.take().unwrap();
    let (done, is_done) = mpsc::channel();
    let (is_seen, mut second, went_on) = std::thread::scope(|scope| {
        let going = scope.spawn(|| {
            turn.go_on(&mut |_| {}).unwrap();
            done.send(()).unwrap();
        });
        while !scratch.path.join("order").exists() && !going.is_finished() {
            std::thread::yield_now();
        }
        let is_seen = is_in_line(&lock, std::process::id());
        let second = waiting(&lock, "echo second >> order");
        writeln!(input, "enough").unwrap();
        let went_on = is_done.recv_timeout(Duration::from_secs(60));
        drop(input);
        (is_seen, second, went_on)
    });
    assert!(is_seen, "nobody can see that it waits");
    assert_eq!(went_on, Ok(()), "it waits for more than its turn");
    assert_eq!(scratch.read("order"), "first\n");
    drop(turn);
    assert!(first.wait().is_ok() && second.wait().unwrap().success());
    assert_eq!(scratch.read("order"), "first\nsecond\n");
}

/// The first of the others gets in line behind the run before that begins, and the second one while the first one measures.
/// A turn lasts no longer here than ori's first try, which is a single build, or than one round.
#[test]
fn others_get_their_turn_between_two_rounds() {
    let short = |settings: &str| settings.replace("turn_seconds = 60", "turn_seconds = 0");
    let project = Project::new("between-rounds", "echo ori >> ../../order\nexec $rustc $all", short);
    let (project, mut wanted) = around(project);
    wanted.only = vec!["own/abc".into()];
    let held = File::create(&wanted.lock).unwrap();
    flock(&held, FlockOperation::LockExclusive).unwrap();
    let has_come =
        |other| std::fs::read_to_string(project.scratch.path.join("order")).is_ok_and(|all| all.contains(other));
    let (ran, others) = std::thread::scope(|scope| {
        let running = scope.spawn(|| run(&wanted, &mut |_| {}));
        while !running.is_finished() && !is_in_line(&wanted.lock, std::process::id()) {
            std::thread::yield_now();
        }
        let mut first = waiting(&wanted.lock, "echo first >> order; read -r line");
        drop(held);
        while !running.is_finished() && !has_come("first") {
            std::thread::yield_now();
        }
        let second = waiting(&wanted.lock, "echo second >> order");
        writeln!(first.stdin.take().unwrap(), "enough").unwrap();
        (running.join().unwrap(), [first, second])
    });
    assert_eq!(ran.unwrap().failed, [""; 0]);
    assert!(others.into_iter().all(|mut other| other.wait().unwrap().success()));
    let order = project.scratch.read("order");
    let order: Vec<&str> = order.lines().collect();
    let builds: Vec<usize> = order.split(|line| *line != "ori").map(<[_]>::len).collect();
    assert!(matches!(builds[..], [1, one, other] if one > 1 && one == other), "{order:?}");
}
