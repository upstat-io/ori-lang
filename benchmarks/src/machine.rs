//! The machine that everything is measured on, and how busy it is with something else meanwhile.

use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use nix::sys::resource::{UsageWho, getrusage};

use crate::records::Machine;

/// Finds out what this machine is.
pub(crate) fn describe() -> Result<Machine> {
    let [cpu, memory, kernel] = ["/proc/cpuinfo", "/proc/meminfo", "/proc/sys/kernel/osrelease"]
        .map(|file| std::fs::read_to_string(file).with_context(|| format!("cannot read {file}")));
    let (name, cores) = processors(&cpu?).context("the system does not say which processor this is")?;
    let memory = total_memory(&memory?).context("the system does not say how much memory there is")?;
    Ok(Machine { cpu: name, cores, memory, kernel: kernel?.trim().to_string() })
}

/// The name of the processors, and how many cores they have together. A core that runs two threads is one.
fn processors(cpuinfo: &str) -> Option<(String, u64)> {
    let values = |name: &'static str| {
        let of = move |line: &str| {
            line.split_once(':').filter(|(key, _)| key.trim() == name).map(|(_, value)| value.trim().to_string())
        };
        cpuinfo.lines().filter_map(of)
    };
    let sockets = values("physical id").collect::<std::collections::BTreeSet<_>>().len().max(1);
    let cores: u64 = values("cpu cores").next()?.parse().ok()?;
    Some((values("model name").next()?, cores * sockets as u64))
}

fn total_memory(meminfo: &str) -> Option<u64> {
    let line = meminfo.lines().find_map(|line| line.strip_prefix("MemTotal:"))?;
    line.trim().strip_suffix(" kB")?.trim().parse().ok().map(|kib: u64| kib * 1024)
}

/// How busy the processors were while something was measured, without what the measuring itself needed.
#[derive(Default)]
pub struct Load {
    /// All added up, in seconds.
    others: f64,
    all: f64,
    spent: Duration,
}

struct Moment {
    busy: f64,
    all: f64,
    own: f64,
}

impl Load {
    /// Does something and takes note of how busy the machine was in that time. Tells how long it took.
    pub(crate) fn during(&mut self, work: impl FnOnce() -> Result<()>) -> Result<Duration> {
        let (before, begin) = (Moment::now()?, Instant::now());
        work()?;
        let spent = begin.elapsed();
        let after = Moment::now()?;
        self.spent += spent;
        self.all += after.all - before.all;
        self.others += (after.busy - before.busy - (after.own - before.own)).max(0.0);
        Ok(spent)
    }

    /// How long all of it took, without anything in between.
    pub(crate) fn spent(&self) -> Duration {
        self.spent
    }

    /// The share of the processors that others kept busy, from 0 to 1.
    pub(crate) fn share(&self) -> f64 {
        if self.all > 0.0 { (self.others / self.all).clamp(0.0, 1.0) } else { 0.0 }
    }
}

impl Moment {
    fn now() -> Result<Moment> {
        let stat = std::fs::read_to_string("/proc/stat").context("cannot read /proc/stat")?;
        let (busy, all) = times(&stat).context("the system does not say how busy it is")?;
        let own = [UsageWho::RUSAGE_SELF, UsageWho::RUSAGE_CHILDREN].map(getrusage);
        let mut seconds = 0.0;
        for used in own {
            let used = used?;
            for time in [used.user_time(), used.system_time()] {
                seconds += time.tv_sec() as f64 + time.tv_usec() as f64 / 1e6;
            }
        }
        ensure!(all >= busy, "the system says that it was busy for longer than it runs");
        Ok(Moment { busy, all, own: seconds })
    }
}

/// How many seconds all processors together have been busy, and how many there were.
fn times(stat: &str) -> Option<(f64, f64)> {
    /// What the system counts in, whatever it uses inside.
    const TICKS_A_SECOND: f64 = 100.0;
    let line = stat.lines().find_map(|line| line.strip_prefix("cpu "))?;
    // In front are the program's time, that of low priority and the system's, then idling and waiting for disks, then
    // interruptions and what other machines took. What follows is already part of the first two.
    let ticks: Vec<f64> = line.split_whitespace().take(8).map(str::parse).collect::<Result<_, _>>().ok()?;
    let idle = ticks.get(3)? + ticks.get(4)?;
    let all: f64 = ticks.iter().sum();
    Some(((all - idle) / TICKS_A_SECOND, all / TICKS_A_SECOND))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cores_and_memory_are_read_from_what_the_system_says() {
        let one = "processor\t: 0\nmodel name\t: Fast CPU 3\nphysical id\t: 0\ncpu cores\t: 4\n\n";
        let two = one.replace("physical id\t: 0", "physical id\t: 1");
        assert_eq!(processors(&one.repeat(8)), Some(("Fast CPU 3".to_string(), 4)));
        assert_eq!(processors(&format!("{one}{two}")), Some(("Fast CPU 3".to_string(), 8)));
        assert_eq!(processors("nothing"), None);
        assert_eq!(total_memory("MemTotal:       16 kB\nMemFree: 2 kB\n"), Some(16384));
        assert_eq!(total_memory("MemFree: 2 kB\n"), None);
    }

    #[test]
    fn waiting_for_a_disk_is_not_being_busy() {
        assert_eq!(times("cpu  100 0 100 300 400 50 50 0 77 0\ncpu0 1 1 1 1\n"), Some((3.0, 10.0)));
        assert_eq!(times("cpu  1 x\n"), None);
        assert_eq!(times(""), None);
    }

    #[test]
    fn own_work_does_not_count_as_someone_elses() {
        assert_eq!(Load::default().share(), 0.0);
        let mut load = Load::default();
        load.during(|| work(30_000_000)).unwrap();
        assert!((0.0..=1.0).contains(&load.share()));
        assert!(load.during(|| anyhow::bail!("no")).is_err());
    }

    #[test]
    fn what_happens_in_between_takes_no_time() {
        let mut load = Load::default();
        let begin = Instant::now();
        let first = load.during(|| work(3_000_000)).unwrap();
        let between = Instant::now();
        work(3_000_000).unwrap();
        let between = between.elapsed();
        let second = load.during(|| work(3_000_000)).unwrap();
        assert!(first > Duration::ZERO && second > Duration::ZERO && load.spent() == first + second);
        assert!(load.spent() <= begin.elapsed() - between);
    }

    fn work(steps: u64) -> Result<()> {
        std::hint::black_box((0..steps).fold(0, |sum, n| sum ^ std::hint::black_box(n)));
        Ok(())
    }
}
