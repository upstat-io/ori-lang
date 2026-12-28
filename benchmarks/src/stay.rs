//! Lets a compiler stay after its first build and asks it for others, to see what each of them takes.
//!
//! Such a compiler builds again with every line on its standard input, and ends when there are no more. After each build it
//! answers with one line on its standard output, which begins with `built` if all went well.

use std::ffi::OsString;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, ChildStdout, Command, Stdio};
use std::time::Instant;

use anyhow::{Context, Result};
use nix::unistd::Pid;
use perf_event::Counter;
use serde::{Deserialize, Serialize};

use crate::counters::{self, Counters};
use crate::outcome::{Answer, End, Figures, Report};
use crate::trace;

/// What is done after a build, before the next one is asked for.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Turn {
    /// The name of a copy that is made of the program. The program itself stays where it is, because the next build may
    /// change only a part of it.
    pub copy: Option<PathBuf>,
    /// A file that takes the place of another one.
    pub put: Option<[PathBuf; 2]>,
}

/// Has the compiler build once and then again after each of these turns, until one of the builds goes wrong. The report
/// holds an answer for each build that was tried. `made` is the program that all of them make.
pub(crate) fn stay(
    program: &OsString,
    arguments: &[OsString],
    events: &[String],
    made: &Path,
    turns: &[Turn],
) -> Result<Report> {
    let (processor, events) = (counters::processor_time(), Counters::of(events));
    let began = Instant::now();
    let child = Command::new(program).args(arguments).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => {
            eprintln!("{error}");
            return Ok(Report::of(End::NotStarted, Figures::new()));
        }
    };
    let mut compiler = Compiler {
        pid: Pid::from_raw(child.id().cast_signed()),
        asks: child.stdin.take().context("the compiler has no standard input")?,
        says: BufReader::new(child.stdout.take().context("the compiler has no standard output")?),
        made,
        processor,
        events,
    };
    let mut answers = vec![compiler.answer(began, &Figures::new())?];
    for Turn { copy, put } in turns {
        if !answers.last().is_some_and(|answer| answer.is_built) {
            break;
        }
        if let Some(copy) = copy {
            copy_of(made, copy).with_context(|| format!("cannot copy {}", made.display()))?;
        }
        if let Some([from, to]) = put {
            std::fs::rename(from, to).with_context(|| format!("cannot replace {}", to.display()))?;
        }
        answers.push(compiler.ask()?);
    }
    let Compiler { asks, mut says, .. } = compiler;
    drop(asks);
    // If it still had something to say, it could not end before somebody has read that.
    says.read_to_end(&mut vec![]).context("cannot hear the end of what the compiler says")?;
    let end = End::of(child.wait()?)?;
    Ok(Report { end, figures: Figures::new(), answers })
}

/// One that is still there.
struct Compiler<'a> {
    pid: Pid,
    asks: ChildStdin,
    says: BufReader<ChildStdout>,
    made: &'a Path,
    /// Counts nanoseconds. What the system says about a process that has not ended yet leaves out the processes that it has
    /// started.
    processor: Option<Counter>,
    events: Counters,
}

impl Compiler<'_> {
    /// Has it build once more.
    fn ask(&mut self) -> Result<Answer> {
        // Lets the system find out anew how much memory it holds at most.
        let is_anew = std::fs::write(format!("/proc/{}/clear_refs", self.pid), "5").is_ok();
        let before = self.used();
        let began = Instant::now();
        let asked = self.asks.write_all(b"\n");
        // If it is gone, it does not answer either, and that says more.
        let mut answer = self.answer(began, &before)?;
        asked.context("cannot ask the compiler for a build")?;
        if !is_anew {
            answer.figures.remove("memory");
        }
        Ok(answer)
    }

    /// Waits for the end of a build that began at that moment, when this much had been used already.
    fn answer(&mut self, began: Instant, before: &Figures) -> Result<Answer> {
        let mut line = vec![];
        self.says.read_until(b'\n', &mut line).context("cannot hear what the compiler answers")?;
        let clock = began.elapsed().as_secs_f64() * 1e3;
        // A counter that has missed something gives nothing from then on. So a figure is only missing from before if nothing
        // had begun yet.
        let since = |(name, used): (String, f64)| {
            let before = before.get(&name).unwrap_or(&0.0);
            (name, used - before)
        };
        let mut figures: Figures = self.used().into_iter().map(since).collect();
        figures.insert("clock".to_string(), clock);
        figures.extend(trace::most_memory(self.pid)?.map(|bytes| ("memory".to_string(), bytes)));
        let is_built = line.starts_with(b"built") && self.made.is_file();
        Ok(Answer { is_built, figures, messages: messages()? })
    }

    /// Everything that it has used since it began.
    fn used(&mut self) -> Figures {
        let mut used = self.events.read();
        let processor = self.processor.as_mut().and_then(counters::whole_count);
        used.extend(processor.map(|nanoseconds| ("processor".to_string(), nanoseconds / 1e6)));
        used
    }
}

/// Writes what a file holds to another one, which can be run if the first one can.
///
/// The system could also let both share one place on the disk. Then it would have to take them apart when the first one
/// changes, and the compiler would have to wait for that.
fn copy_of(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::write(to, std::fs::read(from)?)?;
    std::fs::set_permissions(to, std::fs::metadata(from)?.permissions())
}

/// How much has been written to the standard error, which is one file for the compiler and for this process.
fn messages() -> Result<u64> {
    let file = File::from(std::io::stderr().as_fd().try_clone_to_owned()?);
    Ok(file.metadata().context("cannot tell how much the compiler has written")?.len())
}
