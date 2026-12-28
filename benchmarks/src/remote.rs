//! Runs the benchmarks on another machine: brings everything there, lets it measure, and fetches the records.
//!
//! The other machine needs bwrap, a linker for C, and the pinned Rust release in the same place as here.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, ensure};

use crate::files;
use crate::import::TASKS;
use crate::programs::{OWN, PUBLISHED};
use crate::records::{Record, from_lines};
use crate::run::Wanted;
use crate::tables::TABLES;

/// Runs what is wanted on the host. `folder` is made in the home folder there and is gone afterwards.
pub(crate) fn run(host: &str, folder: &str, wanted: &Wanted, say: &mut dyn FnMut(&str)) -> Result<()> {
    let is_name = |text: &str| {
        !text.is_empty()
            && text.chars().all(|c| c.is_ascii_alphanumeric() || "-_.@".contains(c))
            && !text.starts_with(['-', '.'])
    };
    ensure!(is_name(host) && is_name(folder), "{host}:{folder} is no place to run anything");
    // Only this connection can change the folder. Each read waits for word that the records are safe here.
    // If the connection breaks, the read fails and the next run finds them where they were.
    let work = format!(
        r#"
        test . -ef ../{folder} || exit 1
        if test -e {RECORDS}; then cat {RECORDS} || exit 1; fi
        printf '\0'
        read -r bytes || exit 1
        find . -mindepth 1 -delete || exit 1
        head -c "$bytes" | tar -xf - || exit 1
        {} </dev/null >/dev/null
        status=$?
        if test -s {RECORDS}; then
            cat {RECORDS} && printf '\0' && read -r saved && test "$saved" = saved || exit 1
        else
            printf '\0'
        fi
        cd .. && rm -rf {folder} || exit 1
        exit "$status"
        "#,
        command(wanted)?
    );
    let enter = format!("mkdir -p {folder} && test ! -L {folder} && cd {folder}");
    let lock = format!("{enter} && exec flock --nonblock . sh -c {}", quoted(&work));
    files::empty(&wanted.scratch)?;
    let mut ssh = Command::new("setpriv")
        .args(["--pdeathsig", "TERM", "--", "ssh", host, "--", &lock])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("cannot start ssh")?;
    let mut from = BufReader::new(ssh.stdout.take().context("no output from ssh")?);
    let to = ssh.stdin.as_mut().context("no input to ssh")?;
    let sent = (|| -> Result<()> {
        let why = || format!("{host} cannot be reached, or another run is using the folder {folder} there");
        save_earlier(&receive(&mut from).with_context(why)?, wanted, say)?;
        let mut packed = pack(wanted, say)?;
        let bytes = packed.metadata()?.len();
        writeln!(to, "{bytes}")?;
        ensure!(io::copy(&mut packed, to)? == bytes, "the upload was cut short");
        // Even a failed run can have measurements. Only those need a receipt.
        let records = receive(&mut from)?;
        if !records.is_empty() {
            files::replace(&wanted.out, &records)?;
            writeln!(to, "saved")?;
        }
        Ok(())
    })();
    // Waiting closes the input as well, so a failed transfer releases the lock.
    let status = ssh.wait();
    files::remove(&wanted.scratch)?;
    sent?;
    let status = status?;
    ensure!(status.success(), "the run on {host} failed: {status}");
    Ok(())
}

const RECORDS: &str = "records.jsonl";

/// A zero byte cannot occur in the lines of JSON. Without it the connection broke before the last line arrived.
fn receive(from: &mut impl BufRead) -> Result<String> {
    let mut bytes = vec![];
    from.read_until(0, &mut bytes)?;
    ensure!(bytes.pop() == Some(0), "ssh failed before all records arrived");
    Ok(String::from_utf8(bytes)?)
}

/// A run that was cut short has left there what it had measured until then. It comes here before the next one replaces it.
fn save_earlier(text: &str, wanted: &Wanted, say: &mut dyn FnMut(&str)) -> Result<()> {
    if text.is_empty() {
        return Ok(());
    }
    let records = from_lines(text).context("cannot read what an earlier run has left")?;
    let run = records.iter().find_map(|record| if let Record::Run(run) = record { Some(&run.id) } else { None });
    let run = run.context("the earlier records name no run")?.as_str();
    ensure!(run.parse::<jiff::Timestamp>().is_ok() && !run.contains('/'), "invalid earlier run name");
    let name = wanted.out.file_stem().context("the records go into a file")?.to_string_lossy();
    let beside = wanted.out.with_file_name(format!("{name}-{run}.jsonl"));
    files::recover(&beside, text)?;
    say(&format!("an earlier run there was cut short, and what it had measured is in {}", beside.display()));
    Ok(())
}

/// The size of the archive tells the other end where to stop reading and wait for the receipt.
fn pack(wanted: &Wanted, say: &mut dyn FnMut(&str)) -> Result<File> {
    let folder = &wanted.scratch;
    let packed = folder.join("run.tar");
    std::fs::copy(&wanted.launcher, folder.join("benchmarks-runner"))?;
    wanted.ori.put(&folder.join("ori"), &folder.join("work"), say)?;
    let place = Path::new(&wanted.place);
    let parts = TABLES.into_iter().chain([TASKS, OWN, PUBLISHED]).map(|name| place.join(name));
    let status = Command::new("tar")
        .current_dir(folder)
        .arg("-cf")
        .arg(&packed)
        .args(["benchmarks-runner", "ori", "-C"])
        .arg(wanted.folder.parent().context("the tables lie in a project")?)
        .arg("--")
        .args(parts)
        .status()?;
    ensure!(status.success(), "tar failed: {status}");
    Ok(File::open(packed)?)
}

/// What the other machine is asked to do in that folder.
fn command(wanted: &Wanted) -> Result<String> {
    let toolchain = written(&wanted.toolchain)?;
    let options = ["--ori", "ori", "--commit", &wanted.commit, "--toolchain", toolchain, "--out", RECORDS];
    let words = ["./benchmarks-runner", "run"].into_iter().chain(options).chain(wanted.only.iter().map(String::as_str));
    Ok(words.map(quoted).collect::<Vec<_>>().join(" "))
}

/// A word that a shell takes as it is.
fn quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

fn written(path: &Path) -> Result<&str> {
    path.to_str().with_context(|| format!("{} cannot be written down", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shell_takes_every_word_as_it_is() {
        for word in ["plain", "two words", "it's", "$(touch x) `y` \"z\" ;", "", "a\nb"] {
            let output = Command::new("/bin/sh").arg("-c").arg(format!("printf %s {}", quoted(word))).output().unwrap();
            assert_eq!(String::from_utf8(output.stdout).unwrap(), word);
        }
    }
}
