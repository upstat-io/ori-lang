//! Runs commands from outside: with an end to their time, and with nothing left behind.

use std::ffi::OsStr;
use std::fs::File;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::process::{Pid, PidfdFlags, Signal, kill_process_group, pidfd_open};

use crate::launch::Order;
use crate::outcome::Report;

/// The command for a program that the system is to end if it writes more than it may. Python switches that signal off for
/// itself and for whatever it starts, and it stays like that until somebody switches it on again.
pub fn held_to_limits(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new("env");
    command.arg("--default-signal=XFSZ").arg(program);
    command
}

/// Runs the command to its end. `None` means that its time was up. Whatever it has started ends with it either way.
pub(crate) fn finish(command: &mut Command, limit: Duration) -> Result<Option<ExitStatus>> {
    let program = command.get_program().to_owned();
    let mut child = command.process_group(0).spawn().with_context(|| format!("cannot start {}", program.display()))?;
    let group = Pid::from_child(&child);
    let ended = pidfd_open(group, PidfdFlags::empty()).context("cannot watch the command")?;
    let limit = Timespec { tv_sec: limit.as_secs().cast_signed(), tv_nsec: limit.subsec_nanos().into() };
    let in_time = poll(&mut [PollFd::new(&ended, PollFlags::IN)], Some(&limit)).is_ok_and(|n| n > 0);
    // The number of the group cannot belong to another one yet, since nobody has asked how the command ended.
    let killed = kill_process_group(group, Signal::KILL);
    let status = child.wait()?;
    killed.context("cannot end what the command has started")?;
    Ok(in_time.then_some(status))
}

/// Starts programs through the launcher and gives back what it reports.
pub struct Launcher {
    /// This crate's own program.
    pub program: PathBuf,
    /// Where the output and the report of the last program lie.
    pub folder: PathBuf,
}

/// What a program did.
#[derive(Clone, Debug)]
pub struct Ran {
    /// `None` if its time was up.
    pub report: Option<Report>,
    pub out: Vec<u8>,
    pub err: Vec<u8>,
}

impl Launcher {
    /// Runs a program. The command is what the launcher itself is started with, and may put a sandbox around it.
    pub fn run(&self, mut command: Command, program: &Path, arguments: &[String], order: &Order) -> Result<Ran> {
        let [out, err, report] = ["out", "err", "report"].map(|name| self.folder.join(name));
        let create = |file: &Path| File::create(file).with_context(|| format!("cannot write {}", file.display()));
        let words = serde_json::to_string(order).expect("an order is plain data");
        command.arg("launch").arg(words).arg(program).args(arguments);
        // The launcher writes its report to its standard input, which the program does not get to see.
        command.stdin(Stdio::from(create(&report)?)).stdout(create(&out)?).stderr(create(&err)?);
        let status = finish(&mut command, Duration::from_secs(order.limits.seconds))?;
        let read = |file: &Path| std::fs::read(file).with_context(|| format!("cannot read {}", file.display()));
        let (out, err) = (read(&out)?, read(&err)?);
        let report = match status {
            Some(status) => {
                ensure!(status.success(), "the launcher failed: {}", String::from_utf8_lossy(&err).trim());
                Some(serde_json::from_slice(&read(&report)?).context("the launcher's report is not valid")?)
            }
            None => None,
        };
        Ok(Ran { report, out, err })
    }
}
