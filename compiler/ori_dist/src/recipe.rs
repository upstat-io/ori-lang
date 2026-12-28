//! What is built and how, as data. Only what Cargo has no setting for stands here. The rest is the profile `dist` of the
//! workspace.

use std::path::{Path, PathBuf};

/// A compiler, and how to build it as well as can be.
pub struct Recipe {
    /// The folder of the workspace that it belongs to.
    pub workspace: PathBuf,
    /// A folder for what lies around during the build. It is empty afterwards.
    pub scratch: PathBuf,
    /// The package in it, and the program that this gives.
    pub package: String,
    pub program: String,
    /// What rustc is told in both builds.
    pub flags: Vec<String>,
    /// The folder with the programs of the [training](crate::training).
    pub training: PathBuf,
    /// What the compiler is told whenever it builds a crate.
    pub arguments: Vec<String>,
    /// What it is told besides, once for each of these.
    pub ways: Vec<Vec<String>>,
}

/// The program always lies at the same address, so that nothing in it has to be adjusted when it starts.
const FLAGS: &[&str] = &["-Crelocation-model=static"];

const ARGUMENTS: &[&str] = &["--edition", "2024", "-Z", "unstable-options", "-C", "panic=immediate-abort"];

/// As Cargo calls a compiler for its profiles `dev` and `release`.
const WAYS: [&[&str]; 2] = [&["-C", "debuginfo=2"], &["-C", "opt-level=3"]];

impl Recipe {
    /// The one for ori, from the sources that this crate belongs to.
    pub fn ori() -> Recipe {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        Recipe {
            workspace: here.join(".."),
            scratch: here.join("../../.local/ori_dist"),
            package: "ori_driver".to_string(),
            program: "ori".to_string(),
            flags: owned(FLAGS),
            training: here.join("training"),
            arguments: owned(ARGUMENTS),
            ways: WAYS.map(owned).into(),
        }
    }
}

fn owned(texts: &[&str]) -> Vec<String> {
    texts.iter().map(ToString::to_string).collect()
}
