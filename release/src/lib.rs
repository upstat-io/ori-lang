//! Makes the files of a release out of an ori that `ori_dist` has built. In the folder `release`,
//!
//! ```text
//! cargo run -- <tag> <ori> <folder>
//! ```
//!
//! makes the folder and puts into it
//!
//! - `files/ori-<version>-x86_64-unknown-linux-gnu.tar.gz` with the program, the README, and the licences of everything that
//!   the program is made of,
//! - `files/SHA256SUMS`, by which everybody can see that they have loaded the same file,
//! - `notes.md`, which says what the version has brought.
//!
//! It refuses a program that would not start on every system that Ori is meant for.

mod command;
mod library;
mod licences;
mod notes;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, ensure};

/// Where the program runs. It stands in the name of the file, and the script that installs ori looks for that.
const TARGET: &str = "x86_64-unknown-linux-gnu";

/// The folders of the repository from which a release is made.
pub struct Source {
    /// What a visitor reads: the README, the licences and the changelog.
    pub texts: PathBuf,
    pub compiler: PathBuf,
}

impl Source {
    /// The repository that this crate belongs to.
    pub fn here() -> Result<Source> {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        // Where Ori is developed, the compiler lies one folder further up than the texts.
        let compiler = here.ancestors().map(|folder| folder.join("compiler")).find(|folder| folder.is_dir());
        Ok(Source {
            texts: here.join(".."),
            compiler: compiler.context("there is no folder `compiler` beside this crate")?,
        })
    }
}

/// Makes the files for the release with this tag in a folder that is not there yet.
pub fn make(source: &Source, tag: &str, program: &Path, folder: &Path) -> Result<()> {
    let version = version(program)?;
    ensure!(tag == format!("v{version}"), "the tag is {tag}, but the program calls itself {version}");
    library::check(program)?;
    let notes = notes::of(&source.texts.join("CHANGELOG.md"), &version)?;

    let (name, files) = (format!("ori-{version}-{TARGET}"), folder.join("files"));
    let unpacked = folder.join(&name);
    for new in [folder, &files, &unpacked, &unpacked.join("bin"), &unpacked.join("licences")] {
        fs::create_dir(new).with_context(|| format!("cannot make the folder {}", new.display()))?;
    }
    copy(program, &unpacked.join("bin/ori"))?;
    for text in ["README.md", "LICENSE-MIT", "LICENSE-APACHE"] {
        copy(&source.texts.join(text), &unpacked.join(text))?;
    }
    write(&unpacked.join("licences/others.txt"), licences::of_others(source)?)?;
    copy(&licences::of_the_library(&source.compiler)?, &unpacked.join("licences/rust-library.html"))?;

    pack(folder, &name)?;
    fs::remove_dir_all(&unpacked).with_context(|| format!("cannot delete {}", unpacked.display()))?;
    write(&folder.join("notes.md"), notes)
}

/// What the program calls itself.
fn version(program: &Path) -> Result<String> {
    let said = command::output(Command::new(program).arg("-V"))?;
    let version = said.strip_prefix("ori ").and_then(|rest| rest.split_whitespace().next());
    version.map(str::to_string).with_context(|| format!("{} does not say its version, but {said:?}", program.display()))
}

/// Packs a folder without the names of whoever does it, and writes down the checksum.
fn pack(folder: &Path, name: &str) -> Result<()> {
    let archive = format!("{name}.tar.gz");
    let mut tar = Command::new("tar");
    tar.args(["--create", "--gzip", "--sort=name", "--owner=0", "--group=0", "--numeric-owner"]);
    command::output(tar.current_dir(folder).arg("--file").arg(Path::new("files").join(&archive)).arg(name))?;
    let files = folder.join("files");
    let sums = command::output(Command::new("sha256sum").current_dir(&files).arg(&archive))?;
    write(&files.join("SHA256SUMS"), sums)
}

fn copy(from: &Path, to: &Path) -> Result<()> {
    fs::copy(from, to).with_context(|| format!("cannot copy {}", from.display()))?;
    Ok(())
}

fn write(to: &Path, text: String) -> Result<()> {
    fs::write(to, text).with_context(|| format!("cannot write {}", to.display()))
}
