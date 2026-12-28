//! How many threads a program has at once.

use perf_event::data::Record;
use perf_event::events::Software;
use perf_event::{Builder, Clock, ReadFormat, Sampler};
use rustix::thread::{CpuSet, sched_getaffinity};

/// The name of this figure.
pub const THREADS: &str = "threads";

/// Room for what one processor writes down, in bytes. A thread takes 32 of them when it begins, and as many when it ends.
const ROOM: usize = 1 << 15;

/// Takes note of every thread that begins or ends in a program and in whatever that starts, from the moment that it begins.
/// The system writes this down by itself, so nobody has to look again and again, and nothing is missed in between.
pub struct Threads {
    /// Every processor writes into a place of its own.
    notes: Vec<Sampler>,
}

impl Threads {
    /// `None` where the system does not offer that.
    pub fn watch() -> Option<Threads> {
        let allowed = sched_getaffinity(None).ok()?;
        let watch = |processor| {
            let mut builder = Builder::new(Software::DUMMY);
            builder.one_cpu(processor).inherit(true).enable_on_exec(true).task(true);
            // Only then do all of them go by the same time, and say what they had no room for.
            builder.clockid(Clock::MONOTONIC).read_format(ReadFormat::LOST);
            builder.build().ok()?.sampled(ROOM).ok()
        };
        let processors = (0..CpuSet::MAX_CPU).filter(|processor| allowed.is_set(*processor));
        Some(Threads { notes: processors.map(watch).collect::<Option<_>>()? })
    }

    /// The most threads that a process has had at the same time, its first one included. `None` if the system could not
    /// write all of them down.
    pub(crate) fn most(mut self, process: u32) -> Option<usize> {
        let mut turns = vec![];
        for notes in &mut self.notes {
            if notes.read_full().ok()?.lost()? > 0 {
                return None;
            }
            while let Some(note) = notes.next_record() {
                let (thread, begins) = match note.parse_record().ok()? {
                    Record::Fork(thread) => (thread, true),
                    Record::Exit(thread) => (thread, false),
                    _ => continue,
                };
                if thread.pid == process {
                    turns.push((thread.time, begins));
                }
            }
        }
        turns.sort_unstable();
        Some(most(turns.into_iter().map(|(_, begins)| begins)))
    }
}

/// The most that there were at once, if there was one before others began, which is `true`, and ended in this order.
fn most(turns: impl IntoIterator<Item = bool>) -> usize {
    let mut now = 1_usize;
    let after = turns.into_iter().map(|begins| {
        now = if begins { now + 1 } else { now.saturating_sub(1) };
        now
    });
    after.fold(1, usize::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_those_count_that_were_there_together() {
        let (begins, ends) = (true, false);
        assert_eq!(most([]), 1);
        assert_eq!(most([ends]), 1);
        assert_eq!(most([begins, ends, begins, ends]), 2);
        assert_eq!(most([begins, begins, ends, begins, begins, ends, ends, ends]), 4);
        // The first one may be gone before the others are.
        assert_eq!(most([begins, begins, ends, ends, ends]), 3);
    }
}
