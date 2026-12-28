//! Calls ori and rustc on the same source.
#![allow(dead_code, reason = "each test program uses only a part of this")]

use std::fmt::Debug;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Mutex;

pub mod program;

/// A folder for what a test writes, gone when the test is over.
pub struct Folder(PathBuf);

impl Folder {
    pub fn new(name: &str) -> Folder {
        let path = root().join(".local/compiler-tests").join(name);
        // What a test that failed has left behind.
        if path.exists() {
            std::fs::remove_dir_all(&path).unwrap();
        }
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // After a failure the files say more than the message.
        if !std::thread::panicking() {
            std::fs::remove_dir_all(&self.0).unwrap();
        }
    }
}

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// The compiler under test. It cannot handle unwinding yet, nor printing what went wrong.
pub fn ori() -> Command {
    ori_for("2024")
}

pub fn ori_for(edition: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ori"));
    command.env("RUSTC_BOOTSTRAP", "1").args(["--edition", edition]);
    command.args(["-Z", "unstable-options", "-C", "panic=immediate-abort"]);
    command
}

/// The compiler to compare with, in the version that the front end comes from.
pub fn rustc() -> Command {
    rustc_for("2024")
}

pub fn rustc_for(edition: &str) -> Command {
    let mut command = Command::new("rustc");
    command.arg("+1.99.1").env("RUSTC_BOOTSTRAP", "1").args(["--edition", edition, "-C", "panic=abort"]);
    command
}

/// The same command, but it is ended when it takes longer than so many seconds, as when it waits for something that never
/// comes.
pub fn at_most(seconds: u32, command: &Command) -> Command {
    let mut limited = Command::new("timeout");
    limited.arg(seconds.to_string()).arg(command.get_program()).args(command.get_args());
    limited.envs(command.get_envs().filter_map(|(name, value)| Some((name, value?))));
    limited
}

/// What becomes of a program.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Accepted,
    Refused,
}

/// What ori and rustc say about a program that both must accept or both refuse, message by message.
pub fn messages(source: &Path, folder: &Folder, verdict: Verdict) -> [Vec<String>; 2] {
    [ori(), rustc()].map(|mut compiler| {
        let output = compiler.args(["--emit", "obj", "--out-dir"]).arg(folder.file("")).arg(source).output().unwrap();
        let expected = if verdict == Verdict::Accepted { 0 } else { 1 };
        assert_eq!(output.status.code(), Some(expected), "{} is not {verdict:?}: {}", source.display(), text(&output));
        // An empty line ends each message.
        String::from_utf8(output.stderr).unwrap().split_terminator("\n\n").map(String::from).collect()
    })
}

/// Both compilers must say the same about a program. rustc shows what it finds step by step, and ori shows all of it from
/// the top of the source to its end.
pub fn compare_messages(source: &Path, folder: &Folder, verdict: Verdict) -> Result<(), String> {
    let [ours, theirs] = messages(source, folder, verdict);
    if !ours.is_sorted_by_key(|message| place(message)) {
        let places: Vec<_> = ours.iter().map(|message| place(message)).collect();
        return Err(format!("the messages of ori are about these lines and columns: {places:?}"));
    }
    if sorted(&ours) == sorted(&theirs) {
        return Ok(());
    }
    let missing_in = |from: &[String], other: &[String]| {
        let missing = from.iter().filter(|message| !other.contains(message));
        missing.cloned().collect::<Vec<_>>().join("\n\n")
    };
    let (only_ours, only_theirs) = (missing_in(&ours, &theirs), missing_in(&theirs, &ours));
    Err(format!("\n===== only ori says =====\n\n{only_ours}\n===== only rustc says =====\n\n{only_theirs}\n"))
}

/// The line and the column that a message is about. The last ones are about no place, and come behind all others. What a
/// macro has written belongs to the line where the macro is used.
pub fn place(message: &str) -> (u32, u32) {
    let source: Vec<&str> = message.lines().take_while(|line| !line.starts_with("help:")).collect();
    let line_of_use = || {
        let marks = source.iter().position(|line| line.ends_with("in this macro invocation"))?;
        let (number, _) = source[marks - 1].split_once('|')?;
        Some((number.trim().parse().ok()?, 0))
    };
    let place = || {
        let (_, place) = source.get(1)?.split_once("--> ")?;
        let mut numbers = place.rsplit(':').map(str::parse);
        let (column, line) = (numbers.next()?.ok()?, numbers.next()?.ok()?);
        Some((line, column))
    };
    line_of_use().or_else(place).unwrap_or((u32::MAX, 0))
}

/// The messages in an order that does not depend on who gave them.
pub fn sorted(messages: &[String]) -> Vec<String> {
    let mut messages = messages.to_vec();
    messages.sort_by(|one, other| place(one).cmp(&place(other)).then_with(|| one.cmp(other)));
    messages
}

pub fn text(output: &Output) -> String {
    format!("{}\n{}{}", output.status, String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))
}

/// What there is to see of a program from outside. By which signal it ends when it fails is not the same yet: rustc's
/// programs go through the panic handler, and ours stop where they are.
#[derive(PartialEq, Debug)]
pub struct Seen {
    pub printed: Vec<u8>,
    /// `None` if a signal has ended it.
    pub status: Option<i32>,
}

/// Runs a program for a minute at most. If it crashes, the system writes no dump of it.
pub fn run(program: &Path) -> Result<Seen, String> {
    const TOO_LONG: i32 = 124;
    let output = Command::new("prlimit").args(["--core=1", "timeout", "60"]).arg(program).output().unwrap();
    if output.status.code() == Some(TOO_LONG) {
        return Err(format!("{} does not end", program.display()));
    }
    Ok(Seen { status: output.status.code(), printed: output.stdout })
}

/// Writes a script. Another process does that, since a file that is open for writing cannot be run, and what this one has
/// open is open in everything that other tests start meanwhile.
pub fn script(path: &Path, text: &str) {
    let mut tee = Command::new("tee").arg(path).stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap();
    tee.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    assert!(tee.wait().unwrap().success());
    std::fs::set_permissions(path, PermissionsExt::from_mode(0o755)).unwrap();
}

/// The Rust files in a folder, in the order of their names.
pub fn sources(folder: &Path) -> Vec<PathBuf> {
    let files = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
    let mut sources: Vec<PathBuf> = files.filter(|path| path.extension().is_some_and(|e| e == "rs")).collect();
    sources.sort();
    sources
}

/// Does something with each of these, on half of the machine's cores, and gives everything that went wrong at once.
pub fn for_each<T: Debug + Sync>(all: &[T], check: impl Fn(&T) -> Result<(), String> + Sync) {
    let left = Mutex::new(all.iter());
    let problems = Mutex::new(vec![]);
    let next = || left.lock().unwrap().next();
    let work = || {
        while let Some(one) = next() {
            if let Err(problem) = check(one) {
                problems.lock().unwrap().push(format!("{one:?}: {problem}"));
            }
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, |cores| cores.get().div_ceil(2));
    std::thread::scope(|scope| (0..threads).for_each(|_| drop(scope.spawn(work))));
    let problems = problems.into_inner().unwrap();
    assert!(problems.is_empty(), "{} of {} went wrong:\n\n{}", problems.len(), all.len(), problems.join("\n\n"));
}
