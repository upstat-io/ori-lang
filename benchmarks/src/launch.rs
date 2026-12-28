//! Starts one program, holds it to its limits and measures it.
//!
//! This is a process of its own that does nothing else. For a program that is measured it runs inside the sandbox, so
//! that neither the sandbox nor the rest of this crate is counted.

use std::ffi::OsString;
use std::fs::File;
use std::os::fd::AsFd;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Instant;

use anyhow::{Context, Result, bail};
use nix::errno::Errno;
use nix::sys::resource::{UsageWho, getrusage};
use nix::sys::signal::kill;
use nix::sys::wait::{WaitPidFlag, WaitStatus, waitpid};
use nix::unistd::{Pid, close};
use rustix::process::{
    Resource, Rlimit, Signal, getpid, set_child_subreaper, set_parent_process_death_signal, setrlimit,
};
use serde::{Deserialize, Serialize};

use crate::counters::Counters;
use crate::outcome::{End, Figures, Report};
use crate::stay::{self, Turn};
use crate::threads::{THREADS, Threads};
use crate::trace;

/// What a process may use. The clock is watched from outside, and everything else is held by the system.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    /// Time on the clock.
    pub seconds: u64,
    /// Processor time of each process. Unlike the clock, it does not depend on what else the machine does.
    pub processor_seconds: u64,
    /// Address space of each process.
    pub memory_mib: u64,
    /// Size of any one file.
    pub file_mib: u64,
    /// Processes and threads at the same time.
    pub processes: Option<u64>,
}

/// What the launcher is asked to do.
#[derive(Debug, Serialize, Deserialize)]
pub struct Order {
    pub limits: Limits,
    pub way: Way,
}

/// What is taken of a process, and how.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    /// Lets the program run undisturbed and counts these events of the processor, or [`THREADS`].
    Count(Vec<String>),
    /// Stops the program as its main function begins and as it ends, to see when and with how much memory it gets there.
    Trace,
    /// Lets a compiler stay after its first build for one more after each turn, and counts these events in each of them.
    /// `made` is the program that it makes.
    Stay { events: Vec<String>, made: PathBuf, turns: Vec<Turn> },
}

/// Does what the order says. The report goes to the file that standard input is.
pub(crate) fn obey(order: &str, program: &[OsString]) -> Result<()> {
    close_inherited()?;
    let order: Order = serde_json::from_str(order).context("this is no order")?;
    let [program, arguments @ ..] = program else { bail!("there is no program to start") };
    // The program gets an empty input in place of this file, which stays open here and nowhere else.
    let report = File::from(std::io::stdin().as_fd().try_clone_to_owned()?);
    // Whoever asked may be gone before this is done, and then nobody would end it.
    set_parent_process_death_signal(Some(Signal::KILL))?;
    order.limits.apply()?;
    // Whatever loses its parent becomes a child of this process, and cannot get away.
    set_child_subreaper(Some(getpid()))?;
    let result = match order.way {
        Way::Count(events) => count(program, arguments, &events)?,
        Way::Trace => trace::trace(program, arguments)?,
        Way::Stay { events, made, turns } => stay::stay(program, arguments, &events, &made, &turns)?,
    };
    end_leftovers()?;
    serde_json::to_writer(report, &result).context("cannot write the report")
}

/// Closes all files that whoever started this has left open by mistake. The program would get them as well, and a folder
/// among them would lead it out of the sandbox.
fn close_inherited() -> Result<()> {
    let open = std::fs::read_dir("/proc/self/fd").context("cannot see which files are open")?;
    let open: Vec<i32> = open.filter_map(|entry| entry.ok()?.file_name().to_str()?.parse().ok()).collect();
    for file in open.into_iter().filter(|file| *file > 2) {
        match close(file) {
            // One of them was the list itself, which is closed already.
            Ok(()) | Err(Errno::EBADF) => {}
            Err(why) => return Err(why).context("cannot close a file that was left open"),
        }
    }
    Ok(())
}

/// Ends everything that a program has left running. A compiler that stays in memory would otherwise know the program
/// already when it is asked for a clean build of it.
fn end_leftovers() -> Result<()> {
    loop {
        match waitpid(None, Some(WaitPidFlag::WNOHANG)) {
            Err(Errno::ECHILD) => return Ok(()),
            Ok(WaitStatus::StillAlive) => {
                let children =
                    std::fs::read_to_string("/proc/thread-self/children").context("cannot see what is left running")?;
                for child in children.split_whitespace() {
                    kill(Pid::from_raw(child.parse()?), nix::sys::signal::Signal::SIGKILL)?;
                }
                waitpid(None, None)?;
            }
            ended => drop(ended?),
        }
    }
}

impl Limits {
    /// From here on they hold for this process and for all that it starts.
    fn apply(&self) -> Result<()> {
        const MIB: u64 = 1 << 20;
        // Each with its limit and with how much further it may be raised. The value 1 means no core dump at all: with 0, a
        // system that hands dumps to a program would still make one. Where the time on the processor could not be raised,
        // the system would end the process as if somebody had killed it, and not say that its time is up.
        let limits = [
            (Resource::Core, 1, 0),
            (Resource::Cpu, self.processor_seconds, 1),
            (Resource::As, self.memory_mib * MIB, 0),
            (Resource::Fsize, self.file_mib * MIB, 0),
        ];
        for (resource, limit, more) in limits.into_iter().chain(self.processes.map(|limit| (Resource::Nproc, limit, 0)))
        {
            let limit = Rlimit { current: Some(limit), maximum: Some(limit + more) };
            setrlimit(resource, limit).with_context(|| format!("cannot limit {resource:?}"))?;
        }
        Ok(())
    }
}

fn count(program: &OsString, arguments: &[OsString], events: &[String]) -> Result<Report> {
    let mut counters = Counters::of(events);
    let threads = events.iter().any(|event| event == THREADS).then(Threads::watch).flatten();
    let start = Instant::now();
    let child = Command::new(program).args(arguments).stdin(Stdio::null()).spawn();
    let ended = child.and_then(|mut child| Ok((child.id(), child.wait()?)));
    let clock = start.elapsed();
    let (process, status) = match ended {
        Ok(ended) => ended,
        Err(error) => {
            eprintln!("{error}");
            return Ok(Report::of(End::NotStarted, Figures::new()));
        }
    };
    // It has been the only child, and this includes those that it has waited for itself.
    let used = getrusage(UsageWho::RUSAGE_CHILDREN)?;
    let processor =
        [used.user_time(), used.system_time()].into_iter().map(|t| t.tv_sec() as f64 * 1e3 + t.tv_usec() as f64 / 1e3);
    let mut figures = Figures::from([
        ("clock".to_string(), clock.as_secs_f64() * 1e3),
        ("processor".to_string(), processor.sum()),
        ("memory".to_string(), used.max_rss() as f64 * 1024.0),
    ]);
    figures.extend(counters.read());
    figures.extend(threads.and_then(|threads| threads.most(process)).map(|most| (THREADS.to_string(), most as f64)));
    Ok(Report::of(End::of(status)?, figures))
}
