//! What a program counts while it works, and how the next build of it uses that.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, ensure};

/// What rustc is told so that a program counts how often it comes to each place in its code, and notes in which order its
/// functions run for the first time.
pub fn flags_to_count(folder: &Path) -> Vec<String> {
    let into = format!("-Cprofile-generate={}", folder.display());
    // There is room for so many different values at each place where values are counted. rustc's own build found that
    // less can run out.
    let values = "-Cllvm-args=-vp-counters-per-site=4".to_string();
    vec![into, values, "-Cllvm-args=-pgo-temporal-instrumentation".to_string()]
}

/// What rustc is told so that a program is built by what was counted.
///
/// The system brings the file into memory piece by piece, each when something in it is needed for the first time. So what
/// one build of a crate needs lies in as few pieces as possible.
pub fn flags_to_use(counted: &Path) -> Vec<String> {
    let counted = counted.display();
    vec![
        format!("-Cprofile-use={counted}"),
        // The parts of a function that never ran lie apart from the others. Left to itself, LLVM does the same with parts
        // that run seldom, and those are most of what a small build needs.
        "-Cllvm-args=-enable-split-machine-functions".to_string(),
        "-Cllvm-args=-mfs-psi-cutoff=0".to_string(),
        // Functions that run at about the same time lie together.
        format!("-Clink-arg=-Wl,--irpgo-profile={counted}"),
        "-Clink-arg=-Wl,--bp-startup-sort=function".to_string(),
    ]
}

/// Has a program that counts write a file of its own into the folder, so that nothing gets lost between two of them.
pub fn collect(command: &mut Command, folder: &Path) {
    command.env("LLVM_PROFILE_FILE", folder.join("%m-%p.profraw"));
}

/// Adds up what several runs have counted.
pub struct Adder(PathBuf);

impl Adder {
    /// The one that comes with the toolchain of this workspace.
    pub fn find(workspace: &Path) -> Result<Adder> {
        let mut rustc = Command::new("rustc");
        let output = rustc.args(["--print", "target-libdir"]).current_dir(workspace).output();
        let output = output.context("cannot start rustc")?;
        ensure!(output.status.success(), "rustc does not say where its libraries lie");
        let libraries = String::from_utf8(output.stdout).context("rustc says where its libraries lie")?;
        Adder::beside(Path::new(libraries.trim_end()))
    }

    /// The tools of a toolchain lie beside its libraries.
    fn beside(libraries: &Path) -> Result<Adder> {
        let adder = libraries.with_file_name("bin").join("llvm-profdata");
        ensure!(
            adder.is_file(),
            "there is no {}: the toolchain lacks the component `llvm-tools`, which `rustup component add` brings",
            adder.display()
        );
        Ok(Adder(adder))
    }

    /// Puts the sum of all files in a folder into one, of which every run has written one.
    pub fn add_up(&self, folder: &Path, runs: usize, to: &Path) -> Result<()> {
        let files = std::fs::read_dir(folder).map_or(0, Iterator::count);
        ensure!(files >= runs, "of {runs} runs, only {files} have written down what they counted");
        let status = Command::new(&self.0).arg("merge").arg("-o").arg(to).arg(folder).status();
        let status = status.with_context(|| format!("cannot start {}", self.0.display()))?;
        ensure!(status.success(), "what was counted cannot be added up");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_toolchain_without_the_tool_is_told_what_it_lacks() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
        let error = Adder::beside(&folder.join("lib")).err().expect("there is none").to_string();
        assert!(error.contains("ori_dist/bin/llvm-profdata") && error.contains("llvm-tools"), "{error}");
    }
}
