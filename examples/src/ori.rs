//! Calls ori, and the programs that it builds.

use std::env;
use std::ffi::OsStr;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use anyhow::{Context, Result, bail, ensure};

use crate::scratch::Scratch;

/// What everybody has to say to ori for now, since a program cannot say yet why it panics. These options are unstable ones.
const OPTIONS: [&str; 4] = ["-Z", "unstable-options", "-C", "panic=immediate-abort"];

/// The examples are written for this one. Like rustc, ori takes a program for one of 2015 if nobody says anything else.
pub const EDITION: [&str; 2] = ["--edition", "2024"];

/// What people type to build a program, up to its name.
pub fn command() -> String {
    format!("RUSTC_BOOTSTRAP=1 ori {} {}", EDITION.join(" "), OPTIONS.join(" "))
}

/// One ori, and a folder for what it builds.
pub struct Ori {
    program: PathBuf,
    folder: Scratch,
}

/// What a compiler has made of a source: a program, or what it said against it.
pub enum Built {
    Program(Program),
    Refused(String),
}

pub struct Program(PathBuf);

/// How a program has ended.
pub struct Ended {
    pub prints: String,
    /// Its exit status, or the signal that ended it.
    pub status: Result<i32, i32>,
}

impl Ori {
    /// The ori that `ORI` names, or the one that was built last in the folder of the compiler. What it builds lies in a
    /// folder with this name.
    pub fn find(name: &str) -> Result<Ori> {
        let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../compiler/target/release/ori");
        let program = env::var_os("ORI").map_or(built, PathBuf::from);
        let program = program.canonicalize().with_context(|| {
            format!("there is no ori at {}. `cargo build --release` in the folder compiler builds it, or ORI names another one", program.display())
        })?;
        Ok(Ori { program, folder: Scratch::new(name)? })
    }

    /// Where it lies, so that a shell can find it.
    #[cfg(test)]
    pub fn folder(&self) -> &Path {
        self.program.parent().unwrap_or(&self.program)
    }

    pub fn version(&self) -> Result<String> {
        let output = Command::new(&self.program).arg("--version").output().with_context(|| self.cannot_start())?;
        let said = String::from_utf8(output.stdout)?;
        let version = said.strip_prefix("ori ").and_then(|rest| rest.split_whitespace().next());
        version.map(str::to_string).with_context(|| format!("ori does not say its version, but {said:?}"))
    }

    fn cannot_start(&self) -> String {
        format!("{} cannot be started", self.program.display())
    }

    /// Builds a program, together with the files that say how it came about.
    pub fn build(&self, source: &Path, options: &[impl AsRef<OsStr>]) -> Result<Built> {
        let (Some(within), Some(name), Some(stem)) = (source.parent(), source.file_name(), source.file_stem()) else {
            bail!("{} is no file", source.display());
        };
        let to = self.folder.path().join(stem);
        let output = Command::new(&self.program)
            .current_dir(within)
            // It finds no other program there, so none of this needs a C compiler or a linker.
            .env("PATH", self.folder.path())
            .env("RUSTC_BOOTSTRAP", "1")
            .args(OPTIONS)
            .args(["-C", "save-temps"])
            .args(options)
            .arg("-o")
            .args([&*to, Path::new(name)])
            .output()
            .with_context(|| self.cannot_start())?;
        Built::of(output, to)
    }
}

impl Built {
    /// What a compiler has made, if it was to write the program there.
    pub fn of(Output { status, stderr, .. }: Output, to: PathBuf) -> Result<Built> {
        let said = String::from_utf8(stderr)?;
        match status.code() {
            Some(0) if said.is_empty() => Ok(Built::Program(Program(to))),
            Some(0) => bail!("it is built, but not without a word:\n{said}"),
            Some(1) => Ok(Built::Refused(said)),
            _ => bail!("the compiler fails with {status}:\n{said}"),
        }
    }
}

impl Program {
    /// Some of the examples end by a signal on purpose, and whoever runs them is to hear of no crash. A limit of one byte
    /// keeps the system from taking a dump. A limit of 0 does not where it hands dumps to a program.
    pub fn run(&self) -> Result<Ended> {
        let output = Command::new("prlimit").arg("--core=1").arg(&self.0).output();
        let Output { status, stdout, .. } =
            output.with_context(|| format!("prlimit cannot run {}", self.0.display()))?;
        ensure!(!status.core_dumped(), "the system has taken a dump of {}", self.0.display());
        let status = status.code().ok_or_else(|| status.signal().unwrap_or_default());
        Ok(Ended { prints: String::from_utf8(stdout)?, status })
    }

    /// The graph that it was made from.
    pub fn graph(&self) -> PathBuf {
        self.0.with_extension("graph")
    }

    /// Its machine code before it was linked.
    pub fn object(&self) -> PathBuf {
        self.0.with_extension("ori.rcgu.o")
    }
}
