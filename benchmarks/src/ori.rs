//! Gets hold of the ori that is measured. Unless one is given, it is built from a commit of the project, so that what a run
//! measures is what it says.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, ensure};

use crate::files;
use crate::git::Git;

/// What of the project is needed for it.
const PATHS: &[&str] = &["compiler", "rust-toolchain.toml"];
/// The crate among those of the compiler that builds it. It takes the file that ori is to be put into.
const BUILDER: &str = "ori_dist";

/// Where the ori comes from.
pub enum Ori {
    /// It is there already.
    Given(PathBuf),
    /// It is built from a commit of the project in `root`. The one that was built last stays in the folder `kept`, for the
    /// next run.
    Commit { root: PathBuf, commit: String, kept: PathBuf },
}

impl Ori {
    /// Puts it into a file of its own, since others may build a new one at any time. `scratch` is lost.
    pub fn put(&self, file: &Path, scratch: &Path, say: &mut dyn FnMut(&str)) -> Result<()> {
        let from = match self {
            Ori::Given(ori) => ori.clone(),
            Ori::Commit { root, commit, kept } => {
                let ori = kept.join(commit);
                if !ori.is_file() {
                    say(&format!("building ori from the commit {commit}, which takes long"));
                    files::empty(kept)?;
                    build(root, commit, scratch, &ori)?;
                }
                ori
            }
        };
        std::fs::copy(&from, file).with_context(|| format!("there is no ori at {}", from.display()))?;
        Ok(())
    }
}

/// Builds an ori the way that the commit itself builds the one for people, since that is the one to be measured.
fn build(root: &Path, commit: &str, scratch: &Path, to: &Path) -> Result<()> {
    let source = scratch.join("source");
    files::empty(&source)?;
    let git = Git::at(root);
    let entries = git.files(commit, PATHS)?;
    for (entry, content) in entries.iter().zip(git.contents(&entries)?) {
        let file = source.join(&entry.path);
        std::fs::create_dir_all(file.parent().context("a file lies in a folder")?)?;
        std::fs::write(&file, content).with_context(|| format!("cannot write {}", file.display()))?;
    }
    let compiler = source.join("compiler");
    ensure!(
        compiler.join(BUILDER).is_dir(),
        "the commit {commit} does not say how ori is built, because it has no compiler/{BUILDER}"
    );
    // It gets into its place only after the build has come to its end, since whatever lies there is taken for one that works.
    let ori = scratch.join("ori");
    let mut cargo = Command::new("cargo");
    cargo.args(["run", "--quiet", "--locked", "--package", BUILDER, "--"]).arg(&ori);
    // Cargo looks for its settings and for the toolchain where it is started. Whoever started this may have named others.
    cargo.current_dir(&compiler).env_remove("RUSTUP_TOOLCHAIN").env_remove("CARGO_TARGET_DIR").stdin(Stdio::null());
    let status = cargo.status().context("cannot start cargo")?;
    ensure!(status.success(), "ori cannot be built from the commit {commit}");
    std::fs::rename(&ori, to).with_context(|| format!("{BUILDER} has built no ori"))?;
    files::remove(scratch)
}
