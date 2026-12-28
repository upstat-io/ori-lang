//! What came of a process: how it ended, and what was measured until then.

use std::collections::BTreeMap;
use std::os::unix::process::ExitStatusExt;
use std::process::ExitStatus;

use anyhow::{Result, ensure};
use rustix::process::Signal;
use serde::{Deserialize, Serialize};

/// What was measured, by the names that follow the last dot of a metric. Times are in milliseconds, sizes in bytes. What
/// could not be measured is not there.
pub type Figures = BTreeMap<String, f64>;

/// What came of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub end: End,
    pub figures: Figures,
    /// What came of each build, if this was a compiler that stays. Then the figures are here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<Answer>,
}

impl Report {
    /// Of a process that ran once.
    pub(crate) fn of(end: End, figures: Figures) -> Report {
        Report { end, figures, answers: vec![] }
    }
}

/// What came of a build.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    /// Whether the compiler says so, and there is a program.
    pub is_built: bool,
    /// What it took from the question to the answer. For the first build that is from the start of the compiler.
    pub figures: Figures,
    /// How many bytes of messages the compiler had written by then.
    pub messages: u64,
}

/// How a process ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    Exit(i32),
    Signal(i32),
    /// The system does not take the file for a program.
    NotStarted,
}

impl End {
    /// How a process ended, by what the system says of it.
    pub(crate) fn of(status: ExitStatus) -> Result<End> {
        let end = status.code().map(End::Exit).or(status.signal().map(End::Signal));
        ensure!(end.is_some(), "a process neither exited nor was stopped by a signal: {status}");
        Ok(end.expect("checked just now"))
    }

    /// Whether both ended alike. How a program aborts is up to the compiler, so all ways to do that are the same.
    pub(crate) fn is_like(self, other: End) -> bool {
        self == other || self.is_abort() && other.is_abort()
    }

    fn is_abort(self) -> bool {
        let aborts = [Signal::ABORT, Signal::ILL, Signal::TRAP].map(Signal::as_raw);
        matches!(self, End::Signal(signal) if aborts.contains(&signal))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_ways_to_abort_are_alike() {
        let (abort, illegal, segment) = (End::Signal(6), End::Signal(4), End::Signal(11));
        assert!(abort.is_like(illegal) && illegal.is_like(End::Signal(5)));
        assert!(!abort.is_like(segment) && segment.is_like(segment));
        assert!(!End::Exit(6).is_like(abort) && !End::Exit(0).is_like(End::Exit(1)));
    }
}
