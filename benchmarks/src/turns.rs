//! Takes turns with others who measure on the same machine.
//!
//! Whoever measures holds a lock on one file, as `flock <file> <command>` does. All others who ask for it meanwhile stand
//! in line, where everybody on that machine can see them.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use rustix::fs::{FlockOperation, flock, fstat};
use rustix::io::retry_on_intr;
use rustix::process::{Pid, getpid};

/// The right to measure, while nobody else does.
pub struct Turn {
    lock: PathBuf,
    /// How long it lasts before others get theirs.
    length: Duration,
    held: Option<(File, Instant)>,
}

impl Turn {
    /// One that has not begun. `lock` is the file that all who measure on this machine wait for.
    pub fn new(lock: &Path, length: Duration) -> Turn {
        Turn { lock: lock.to_path_buf(), length, held: None }
    }

    /// Whether others get theirs before this goes on.
    pub fn is_over(&self) -> bool {
        self.held.as_ref().is_some_and(|(_, since)| since.elapsed() >= self.length)
    }

    /// Comes back when nobody else measures. Once a turn has lasted its time, all who have been waiting for theirs come
    /// first.
    pub fn go_on(&mut self, say: &mut dyn FnMut(&str)) -> Result<()> {
        if self.held.is_some() && !self.is_over() {
            return Ok(());
        }
        let open = File::options().create(true).append(true).open(&self.lock);
        let file = open.with_context(|| format!("cannot open {}", self.lock.display()))?;
        let locked = if let Some((held, _)) = self.held.take() {
            pass_on(held, &file, say)
        } else if flock(&file, FlockOperation::NonBlockingLockExclusive).is_err() {
            say("somebody else is measuring on this machine, so this waits");
            wait_for(&file)
        } else {
            Ok(())
        };
        locked.with_context(|| format!("cannot lock {}", self.lock.display()))?;
        self.held = Some((file, Instant::now()));
        Ok(())
    }
}

/// Stands in line until the lock is there.
fn wait_for(lock: &File) -> Result<()> {
    Ok(retry_on_intr(|| flock(lock, FlockOperation::LockExclusive))?)
}

/// Gives the lock back, and gets it again as `next` after all who stand in line for it.
///
/// Whoever asks for a lock that has just been given back mostly wins it, because those who wait need a moment to wake up.
/// So this gets in line behind them while the lock is still held.
fn pass_on(held: File, next: &File, say: &mut dyn FnMut(&str)) -> Result<()> {
    std::thread::scope(|scope| {
        let asked = scope.spawn(|| wait_for(next));
        while !asked.is_finished() {
            let waiting = waiting(&held)?;
            if waiting.contains(&getpid()) {
                if waiting.len() > 1 {
                    say("others have been waiting to measure on this machine, so they come first");
                }
                break;
            }
            std::thread::yield_now();
        }
        drop(held);
        asked.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

/// The processes that wait for a lock on the file.
fn waiting(file: &File) -> Result<Vec<Pid>> {
    let locks = std::fs::read_to_string("/proc/locks").context("cannot see who waits for a lock")?;
    Ok(waiting_for(&locks, fstat(file)?.st_ino))
}

/// Reads the system's list of locks. Behind an arrow stands a process that does not have the lock yet:
///
/// ```text
/// 7: FLOCK  ADVISORY  WRITE 4711 00:2f:98 0 EOF
/// 7: -> FLOCK  ADVISORY  WRITE 4712 00:2f:98 0 EOF
/// ```
///
/// After the number of the process come the device and the number of the file. Only the latter tells which file it is: on
/// btrfs the device is another one here than for the file itself.
fn waiting_for(locks: &str, file: u64) -> Vec<Pid> {
    let waiting = |line: &str| {
        let words: Vec<&str> = line.split_whitespace().collect();
        let [_, "->", "FLOCK", _, _, pid, place, ..] = words[..] else { return None };
        let (_, number) = place.rsplit_once(':')?;
        Pid::from_raw(pid.parse().ok()?).filter(|_| number.parse() == Ok(file))
    };
    locks.lines().filter_map(waiting).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_those_who_wait_for_this_file_are_found() {
        let locks = "\
            1: POSIX  ADVISORY  READ 10 00:2f:98 128 128\n\
            1: -> POSIX  ADVISORY  WRITE 11 00:2f:98 128 128\n\
            2: FLOCK  ADVISORY  WRITE 20 00:2f:98 0 EOF\n\
            2: -> FLOCK  ADVISORY  WRITE 21 00:2f:98 0 EOF\n\
            2:  -> FLOCK  ADVISORY  WRITE 22 00:2f:98 0 EOF\n\
            3: FLOCK  ADVISORY  WRITE 30 00:2f:798 0 EOF\n\
            3: -> FLOCK  ADVISORY  WRITE 31 00:2f:798 0 EOF\n";
        let pids = |file| waiting_for(locks, file).into_iter().map(Pid::as_raw_pid).collect::<Vec<_>>();
        assert_eq!(pids(98), [21, 22]);
        assert_eq!(pids(798), [31]);
        assert_eq!(pids(8), [0; 0]);
    }
}
