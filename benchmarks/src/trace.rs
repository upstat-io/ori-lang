//! Watches one program from its first instruction to its end, to see how long it takes to reach its main function and how
//! much memory it has held at once.
//!
//! The memory that the system reports for a finished process also covers what this process held before it became the
//! program, and that can be more than a small program ever needs. So it is read from the process itself as it ends.

use std::convert::Infallible;
use std::ffi::{OsString, c_long};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

use anyhow::{Context, Result, bail};
use nix::sys::ptrace::{self, AddressType, Event, Options};
use nix::sys::signal::Signal;
use nix::sys::wait::{WaitStatus, waitpid};
use nix::unistd::Pid;
use object::{Object, ObjectSymbol};

use crate::outcome::{End, Figures, Report};

/// The word on the command line that asks for [`become_watched`].
pub(crate) const WATCHED: &str = "watched";

/// Runs the program to its end.
pub(crate) fn trace(program: &OsString, arguments: &[OsString]) -> Result<Report> {
    let this = std::env::current_exe().context("cannot tell which program this is")?;
    let child = Command::new(this).arg(WATCHED).arg(program).args(arguments).stdin(Stdio::null()).spawn()?;
    let pid = Pid::from_raw(child.id().cast_signed());
    // It stops as soon as it has become the program.
    if waitpid(pid, None)? != WaitStatus::Stopped(pid, Signal::SIGTRAP) {
        return Ok(Report::of(End::NotStarted, Figures::new()));
    }
    ptrace::setoptions(pid, Options::PTRACE_O_EXITKILL | Options::PTRACE_O_TRACEEXIT | Options::PTRACE_O_TRACEEXEC)?;

    let mut figures = Figures::new();
    let mut main = main_function(pid, Path::new(program))?.map(|address| Stop::plant(pid, address)).transpose()?;
    let begin = Instant::now();
    let go_on = |signal: Option<Signal>| ptrace::cont(pid, signal).and_then(|()| waitpid(pid, None));
    let mut seen = go_on(None)?;
    // This ends with the program, because it goes on after each turn.
    loop {
        let passed_on = match seen {
            WaitStatus::Exited(_, code) => return Ok(Report::of(End::Exit(code), figures)),
            WaitStatus::Signaled(_, signal, _) => return Ok(Report::of(End::Signal(signal as i32), figures)),
            WaitStatus::PtraceEvent(_, _, event) => {
                if event == Event::PTRACE_EVENT_EXIT as i32 {
                    figures.extend(most_memory(pid)?.map(|bytes| ("memory".to_string(), bytes)));
                }
                None
            }
            WaitStatus::Stopped(_, Signal::SIGTRAP) if main.as_ref().is_some_and(|main| main.is_reached(pid)) => {
                figures.insert("start".to_string(), begin.elapsed().as_secs_f64() * 1e3);
                main.take().expect("it was reached").lift(pid)?;
                None
            }
            // It was sent to the program.
            WaitStatus::Stopped(_, signal) => Some(signal),
            other => bail!("the program did something unexpected: {other:?}"),
        };
        seen = go_on(passed_on)?;
    }
}

/// Turns this process into the program, for its parent to watch. Comes back only if that fails.
pub(crate) fn become_watched(program: &[OsString]) -> Result<Infallible> {
    let [program, arguments @ ..] = program else { bail!("there is no program to start") };
    ptrace::traceme()?;
    Err(Command::new(program).args(arguments).exec()).with_context(|| format!("cannot start {}", program.display()))
}

/// A place where the program stops.
struct Stop {
    address: u64,
    /// What belongs there.
    word: c_long,
}

impl Stop {
    fn plant(pid: Pid, address: u64) -> Result<Stop> {
        /// The instruction that stops a process for its watcher.
        const BREAKPOINT: c_long = 0xcc;
        let word = ptrace::read(pid, address as AddressType)?;
        ptrace::write(pid, address as AddressType, word & !0xff | BREAKPOINT)?;
        Ok(Stop { address, word })
    }

    /// Whether the program has just run into it. The processor is one byte further by then.
    fn is_reached(&self, pid: Pid) -> bool {
        ptrace::getregs(pid).is_ok_and(|registers| registers.rip == self.address + 1)
    }

    /// Puts back what belongs there and lets the program go on from it.
    fn lift(self, pid: Pid) -> Result<()> {
        ptrace::write(pid, self.address as AddressType, self.word)?;
        let mut registers = ptrace::getregs(pid)?;
        registers.rip = self.address;
        Ok(ptrace::setregs(pid, registers)?)
    }
}

/// Where the main function lies in the running process. `None` if the file does not say, as in a script.
fn main_function(pid: Pid, program: &Path) -> Result<Option<u64>> {
    let bytes = std::fs::read(program).with_context(|| format!("cannot read {}", program.display()))?;
    let Ok(file) = object::File::parse(bytes.as_slice()) else {
        return Ok(None);
    };
    let main = file.symbols().find(|symbol| symbol.is_definition() && symbol.name_bytes() == Ok(b"main"));
    let Some(main) = main else { return Ok(None) };
    // The system puts a program wherever it likes, and tells the process where it has to begin.
    let begins = std::fs::read(format!("/proc/{pid}/auxv"))?;
    let begins = begins_at(&begins).context("the system did not say where the program begins")?;
    Ok(Some(begins.wrapping_sub(file.entry()).wrapping_add(main.address())))
}

/// Reads the pairs of numbers that the system gives each process as it starts.
fn begins_at(auxiliary: &[u8]) -> Option<u64> {
    const AT_ENTRY: u64 = 9;
    let (words, _) = auxiliary.as_chunks();
    let (pairs, _) = words.as_chunks();
    pairs.iter().map(|pair| pair.map(u64::from_ne_bytes)).find_map(|[kind, value]| (kind == AT_ENTRY).then_some(value))
}

/// The most memory that the process has held at once, in bytes. `None` if it has ended.
pub(crate) fn most_memory(pid: Pid) -> Result<Option<f64>> {
    Ok(high_water(&std::fs::read_to_string(format!("/proc/{pid}/status"))?))
}

fn high_water(status: &str) -> Option<f64> {
    let line = status.lines().find_map(|line| line.strip_prefix("VmHWM:"))?;
    let kib: f64 = line.trim().strip_suffix(" kB")?.trim().parse().ok()?;
    Some(kib * 1024.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_beginning_is_found_among_the_pairs() {
        let bytes: Vec<u8> = [6_u64, 4096, 9, 0x5555_0040, 0, 0].iter().flat_map(|word| word.to_ne_bytes()).collect();
        assert_eq!(begins_at(&bytes), Some(0x5555_0040));
        assert_eq!(begins_at(&bytes[..16]), None);
        assert_eq!(begins_at(&bytes[..20]), None);
    }

    #[test]
    fn memory_is_read_from_the_status() {
        assert_eq!(high_water("Name:\tx\nVmPeak:\t  900 kB\nVmHWM:\t    12 kB\n"), Some(12288.0));
        assert_eq!(high_water("Name:\tx\nState:\tZ (zombie)\n"), None);
    }
}
