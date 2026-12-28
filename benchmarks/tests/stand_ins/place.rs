//! Folders for tests, and the small project that a test measures in place of the real one.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::Result;
use benchmarks::files;
use benchmarks::measure::Bench;
use benchmarks::programs::Program;
use benchmarks::records::{Origin, State};
use benchmarks::tables::Tables;

/// This crate's own program, which starts all others.
pub const RUNNER: &str = env!("CARGO_BIN_EXE_benchmarks");

/// A fresh folder below `.local/`. It is removed when it goes out of scope.
pub struct Scratch {
    pub path: PathBuf,
}

impl Scratch {
    pub fn new(name: &str) -> Scratch {
        let project = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("this crate lies in the project");
        let path = project.join(".local/benchmarks-tests").join(format!("{name}-{}", std::process::id()));
        std::fs::create_dir_all(path.parent().expect("it lies in a folder")).expect("can make a folder for all tests");
        std::fs::create_dir(&path).expect("no other test has a folder with this name");
        Scratch { path }
    }

    /// Writes a file, and the folders that it lies in.
    pub fn file(&self, name: &str, text: &str) -> PathBuf {
        let path = self.path.join(name);
        std::fs::create_dir_all(path.parent().expect("it lies in a folder")).expect("can make a folder");
        std::fs::write(&path, text).expect("can write a file");
        path
    }

    pub fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.path.join(name)).expect("the file is there")
    }

    /// Compiles a program with this text.
    pub fn program(&self, name: &str, text: &str) -> PathBuf {
        let (source, program) = (self.file(&format!("{name}.rs"), text), self.path.join(name));
        let mut rustc = Command::new(toolchain().join("bin/rustc"));
        rustc.args(["--edition", "2024", "--crate-name", "program", "-o"]).args([&program, &source]);
        assert!(rustc.status().expect("rustc can be started").success());
        program
    }
}

/// Runs git in a folder of a test, with an author of its own and none of the person's settings.
pub fn git(folder: &Path, args: &[&str]) {
    let mut command = Command::new("git");
    command.arg("-C").arg(folder).args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid"]).args(args);
    command.env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_NOSYSTEM", "1");
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
        command.env_remove(name);
    }
    assert!(command.status().expect("git can be started").success(), "git {args:?}");
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(why) = files::remove(&self.path) {
            eprintln!("{} stays behind: {why:#}", self.path.display());
        }
    }
}

#[test]
fn replacing_a_file_leaves_its_neighbours_alone() {
    let scratch = Scratch::new("replace");
    let out = scratch.file("records.jsonl", "before");
    let other = scratch.file("records.jsonl.new", "kept");
    let link = scratch.path.join("records.jsonl.new1");
    std::os::unix::fs::symlink(&other, &link).unwrap();
    files::replace(&out, "after").unwrap();
    assert_eq!(scratch.read("records.jsonl"), "after");
    assert_eq!(scratch.read("records.jsonl.new"), "kept");
    assert_eq!(std::fs::read_link(link).unwrap(), other);
    assert_eq!(std::fs::read_dir(&scratch.path).unwrap().count(), 3);
}

/// The pinned Rust release, which Cargo comes from as well.
pub fn toolchain() -> PathBuf {
    Path::new(env!("CARGO")).ancestors().nth(2).expect("cargo lies in the release's folder bin").to_path_buf()
}

/// What its rustc says about its version.
pub fn rustc() -> String {
    let output = Command::new(toolchain().join("bin/rustc")).arg("--version").output().expect("rustc can be started");
    let said = String::from_utf8(output.stdout).expect("it can be read");
    said.trim().strip_prefix("rustc ").expect("it begins with its name").to_string()
}

/// Limits that a small program keeps easily, even on a machine with much else to do.
const SETTINGS: &str = r#"
rounds = 2
rounds_alone = 2
enough_seconds = 60
turn_seconds = 60
elsewhere.folder = "none"
large = { lines = 1, only_built = [] }

[compiling]
seconds = 60
processor_seconds = 60
memory_mib = 32768
file_mib = 1024

[running]
seconds = 30
processor_seconds = 1
memory_mib = 512
file_mib = 1
processes = 16

[source]
name = "Tasks"
url = "https://example.invalid/tasks"
commit = "0"
license = "none"
first = "A"
last = "E"
language = "Rust"
editions = ["2024", "2015"]
failing = ["a+b-2"]
"#;

/// Two builds, of which one is made by a script that stands in for ori.
const BUILDS: &str = r#"
[[compiler]]
id = "rustc"
program = "{toolchain}/bin/rustc"

[[compiler]]
id = "ori"
program = "/bin/sh"
arguments = ["{ori}", "{toolchain}/bin/rustc"]

[[build]]
id = "rustc-debug"
compiler = "rustc"
profile = "debug"
flags = ["-C", "panic=abort"]
cache = ["-C", "incremental={cache}"]

[[build]]
id = "ori-debug"
compiler = "ori"
profile = "debug"
flags = ["-C", "panic=abort"]
against = "rustc-debug"
note = "It is a stand-in."
"#;

/// A third one, by the same stand-in while it stays.
const STAYS: &str = r#"
[[build]]
id = "ori-stays"
compiler = "ori"
profile = "debug"
flags = ["-C", "panic=abort"]
stay = ["--stay"]
against = "rustc-debug"
"#;

/// The start of every script. After it, `$rustc` is the real compiler, `$all` are the arguments as they came, and
/// `$output` and `$source` are the two files that they name. `with` compiles the source with a change to it.
const HEAD: &str = r#"
rustc=$1; shift
if [ "$1" = --version ]; then echo "ori 0.0.9 (a stand-in)"; exit; fi
all=$*
while [ "$1" != -o ]; do shift; done
output=$2; source=$3
changed=${source%/*}/changed.rs
with() { sed "$1" $source > $changed; exec $rustc ${all%$source} $changed; }
"#;

/// A stand-in for ori that is rustc in truth.
pub const FAITHFUL: &str = "exec $rustc $all";

/// A small project in which everything can be measured.
pub struct Project {
    pub scratch: Scratch,
    pub tables: Tables,
    pub ori: PathBuf,
}

impl Project {
    /// `script` is what the stand-in for ori does. `change` may alter the settings.
    pub fn new(name: &str, script: &str, change: impl Fn(&str) -> String) -> Project {
        let scratch = Scratch::new(name);
        scratch.file("tables/settings.toml", &change(SETTINGS));
        scratch.file("tables/builds.toml", BUILDS);
        scratch.file("tables/metrics.toml", include_str!("../../metrics.toml"));
        let ori = scratch.file("ori.sh", &format!("{HEAD}{script}\n"));
        let tables = Tables::read(&scratch.path.join("tables")).expect("the tables are valid");
        Project { scratch, tables, ori }
    }

    /// One where no build may take longer than this. So nobody compiles anything there, neither rustc nor the `$rustc` of
    /// the script: both only copy a finished program, which even a busy machine does in time.
    pub fn in_a_hurry(name: &str, script: &str, seconds: u64) -> Project {
        let limit = |settings: &str| {
            settings.replace("[compiling]\nseconds = 60", &format!("[compiling]\nseconds = {seconds}"))
        };
        let mut project = Project::new(name, script, limit);
        let finished = project.scratch.program("finished", "fn main() {}");
        let quick = format!("while [ \"$1\" != -o ]; do shift; done; cp {} $2", finished.display());
        let quick = project.scratch.file("quick.sh", &quick).display().to_string();
        project.tables.compilers[1].arguments[1] = format!("/bin/sh {quick}");
        (project.tables.compilers[0].program, project.tables.compilers[0].arguments) = ("/bin/sh".into(), vec![quick]);
        project
    }

    pub fn with_one_that_stays(self) -> Project {
        self.with_builds(STAYS)
    }

    /// One with more builds, as the table names them.
    pub fn with_builds(mut self, more: &str) -> Project {
        let builds = self.scratch.read("tables/builds.toml") + more;
        self.scratch.file("tables/builds.toml", &builds);
        self.tables.builds = Tables::read(&self.scratch.path.join("tables")).expect("the tables are valid").builds;
        self
    }

    pub fn bench(&self) -> Bench<'_> {
        let folder = self.scratch.path.join("work");
        Bench::new(&self.tables, Path::new(RUNNER), &toolchain(), &self.ori, &folder).expect("the folder can be made")
    }
}

pub fn program(text: &str) -> Program {
    Program {
        id: "test".into(),
        task: None,
        origin: Origin::Own,
        file: "test.rs".into(),
        url: None,
        edition: "2024".into(),
        text: text.into(),
        lines: text.lines().count() as u64,
        shared: None,
        is_failing: false,
        unfit: vec![],
    }
}

/// Does a round of measuring without waiting for anything, and says that it took no time.
pub fn at_once(round: &mut dyn FnMut() -> Result<()>) -> Result<Duration> {
    round().map(|()| Duration::ZERO)
}

/// The state that a program gets with this stand-in for ori, and what is missing for it.
pub fn state(name: &str, script: &str, text: &str) -> (State, Vec<String>) {
    let project = Project::new(name, script, str::to_string);
    project.bench().check(&program(text)).expect("the program can be checked")
}
