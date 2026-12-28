//! Reads files out of git without a working copy, and without anything of the person's settings.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail, ensure};

/// A repository, by the folder that it lies in.
pub struct Git {
    folder: PathBuf,
}

/// A file in a commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    /// git's name for what it holds.
    pub blob: String,
}

impl Git {
    /// The repository in a folder.
    pub fn at(folder: &Path) -> Git {
        Git { folder: folder.to_path_buf() }
    }

    /// Makes a repository that holds one commit of another one, of whose files only the names come at first.
    pub(crate) fn fetch(folder: &Path, url: &str, commit: &str) -> Result<Git> {
        let git = Git::at(folder);
        git.run(&["init", "--quiet"], "")?;
        git.run(&["remote", "add", "origin", url], "")?;
        git.run(&["fetch", "--quiet", "--no-tags", "--depth=1", "--filter=blob:none", "origin", commit], "")?;
        Ok(git)
    }

    /// Fetches what these files hold, all at once.
    pub(crate) fn fetch_contents(&self, entries: &[Entry]) -> Result<()> {
        let blobs: std::collections::BTreeSet<&str> = entries.iter().map(|entry| entry.blob.as_str()).collect();
        let blobs: String = blobs.into_iter().map(|blob| format!("{blob}\n")).collect();
        let how = ["-c", "fetch.negotiationAlgorithm=noop", "fetch", "--quiet", "--no-tags", "--no-write-fetch-head"];
        self.run(
            &[&how[..], &["--recurse-submodules=no", "--filter=blob:none", "--stdin", "origin"]].concat(),
            &blobs,
        )?;
        Ok(())
    }

    /// The full name of a commit, which may be given in any way that git knows.
    pub fn commit(&self, name: &str) -> Result<String> {
        let commit =
            self.run(&["rev-parse", "--verify", "--quiet", "--end-of-options", &format!("{name}^{{commit}}")], "");
        let commit = commit.with_context(|| format!("there is no commit {name}"))?;
        Ok(String::from_utf8_lossy(&commit).trim().to_string())
    }

    /// The ordinary files of a commit below some paths.
    pub(crate) fn files(&self, commit: &str, paths: &[&str]) -> Result<Vec<Entry>> {
        let names = self.run(&[&["ls-tree", "-r", "-z", commit, "--"], paths].concat(), "")?;
        Ok(entries(&String::from_utf8(names).context("a file has no readable name")?))
    }

    /// What files hold, in the order they are asked for.
    pub(crate) fn contents(&self, entries: &[Entry]) -> Result<Vec<Vec<u8>>> {
        let ask: String = entries.iter().map(|entry| format!("{}\n", entry.blob)).collect();
        let contents = split(&self.run(&["cat-file", "--batch"], &ask)?)?;
        ensure!(contents.len() == entries.len(), "git answered {} of {} questions", contents.len(), entries.len());
        Ok(contents)
    }

    fn run(&self, args: &[&str], input: &str) -> Result<Vec<u8>> {
        let mut command = Command::new("git");
        command.arg("-C").arg(&self.folder).args(args).env("LC_ALL", "C").env("GIT_TERMINAL_PROMPT", "0");
        command.env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_NOSYSTEM", "1");
        // git sets these for its hooks, and they would lead to another repository.
        for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
            command.env_remove(name);
        }
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = command.spawn().context("cannot start git")?;
        let mut stdin = child.stdin.take().expect("it is piped");
        let output = std::thread::scope(|scope| {
            // Written from another thread, since git may answer before it has read everything.
            scope.spawn(move || stdin.write_all(input.as_bytes()));
            child.wait_with_output()
        })?;
        if !output.status.success() {
            bail!("git {} failed: {}", args.join(" "), String::from_utf8_lossy(&output.stderr).trim());
        }
        Ok(output.stdout)
    }
}

/// Reads the list of files as git writes it. Links and other repositories are left out.
fn entries(names: &str) -> Vec<Entry> {
    let entry = |line: &str| {
        let (about, path) = line.split_once('\t')?;
        let mut about = about.split(' ');
        let (mode, kind, blob) = (about.next()?, about.next()?, about.next()?);
        (mode.starts_with("100") && kind == "blob").then(|| Entry { path: path.to_string(), blob: blob.to_string() })
    };
    names.split('\0').filter_map(entry).collect()
}

/// Takes the answer of `git cat-file --batch` apart: a line with a size, that many bytes, and a line break, again and
/// again.
fn split(answer: &[u8]) -> Result<Vec<Vec<u8>>> {
    let mut contents = vec![];
    let mut rest = answer;
    while !rest.is_empty() {
        let end = rest.iter().position(|byte| *byte == b'\n').context("git's answer breaks off")?;
        let head = String::from_utf8_lossy(&rest[..end]).into_owned();
        let size = head.rsplit_once(" blob ").and_then(|(_, size)| size.parse::<usize>().ok());
        let size = size.with_context(|| format!("git has no such file: {head}"))?;
        let next = size.checked_add(end + 2).filter(|next| *next <= rest.len()).context("git's answer breaks off")?;
        contents.push(rest[end + 1..next - 1].to_vec());
        rest = &rest[next..];
    }
    Ok(contents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_ordinary_files_are_listed() {
        let names =
            "100644 blob 01\ta/b.rs\x00120000 blob 02\ta/link\x00160000 commit 03\tother\x00100755 blob 04\trun me\x00";
        let entry = |path: &str, blob: &str| Entry { path: path.into(), blob: blob.into() };
        assert_eq!(entries(names), [entry("a/b.rs", "01"), entry("run me", "04")]);
        assert_eq!(entries("nonsense\x00100644 blob\tx\x00"), []);
    }

    #[test]
    fn answers_are_taken_apart_by_their_sizes() {
        assert_eq!(split(b"01 blob 3\na\nb\n02 blob 0\n\n").unwrap(), [b"a\nb".to_vec(), vec![]]);
        assert_eq!(split(b"").unwrap(), Vec::<Vec<u8>>::new());
        let all = [
            &b"01 blob 3\na\n"[..],
            b"01 missing\n",
            b"01 blob 1",
            b"01 blob 1\n",
            b"01 blob 1\na",
            b"01 blob 18446744073709551615\nx\n",
        ];
        for broken in all {
            assert!(split(broken).is_err(), "{}", String::from_utf8_lossy(broken));
        }
    }
}
