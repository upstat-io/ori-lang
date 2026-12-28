//! Has the processor and the system count what a program does.

use perf_event::events::{Event, Hardware, Software};
use perf_event::{Builder, Counter};

use crate::outcome::Figures;

/// The events that the processor can count.
const EVENTS: &[(&str, Hardware)] = &[
    ("instructions", Hardware::INSTRUCTIONS),
    ("cycles", Hardware::CPU_CYCLES),
    ("branches", Hardware::BRANCH_INSTRUCTIONS),
    ("branch-misses", Hardware::BRANCH_MISSES),
    ("cache-references", Hardware::CACHE_REFERENCES),
    ("cache-misses", Hardware::CACHE_MISSES),
];

/// Whether the processor can count something of this name.
pub(crate) fn is_event(name: &str) -> bool {
    EVENTS.iter().any(|(event, _)| *event == name)
}

/// Everything that can be taken of a process.
pub(crate) fn quantities() -> impl Iterator<Item = &'static str> {
    ["clock", "processor", "memory"].into_iter().chain(EVENTS.iter().map(|(name, _)| *name))
}

/// Counts events of the processor from the moment that a program begins, in all its threads and processes, outside of the
/// system's kernel.
pub(crate) struct Counters(Vec<(String, Counter)>);

impl Counters {
    /// Without those that the processor or the system does not offer.
    pub fn of(events: &[String]) -> Counters {
        let counter = |name: &String| {
            let (_, event) = EVENTS.iter().find(|(event, _)| event == name)?;
            Some((name.clone(), counter(*event)?))
        };
        Counters(events.iter().filter_map(counter).collect())
    }

    /// What there has been of each event up to now.
    pub fn read(&mut self) -> Figures {
        self.0.iter_mut().filter_map(|(name, counter)| Some((name.clone(), whole_count(counter)?))).collect()
    }
}

/// Counts the nanoseconds that all threads and processes of a program spend on the processor from the moment it begins, in
/// the program and in the system.
pub(crate) fn processor_time() -> Option<Counter> {
    counter(Software::TASK_CLOCK)
}

fn counter(event: impl Event) -> Option<Counter> {
    Builder::new(event).inherit(true).enable_on_exec(true).build().ok()
}

/// What a counter has come to, unless it could not count all the time.
pub(crate) fn whole_count(counter: &mut Counter) -> Option<f64> {
    let counted = counter.read_count_and_time().ok()?;
    is_whole(counted.time_enabled, counted.time_running).then_some(counted.count as f64)
}

/// Whether the processor counted all the time. When it has to count more than it can at once, it takes turns, and what it
/// gives then is only a part.
fn is_whole(wanted: u64, counted: u64) -> bool {
    wanted > 0 && counted == wanted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_of_a_part_of_the_time_is_none() {
        assert!(is_whole(5, 5) && !is_whole(5, 4) && !is_whole(5, 0));
        // The program never began.
        assert!(!is_whole(0, 0));
    }
}
