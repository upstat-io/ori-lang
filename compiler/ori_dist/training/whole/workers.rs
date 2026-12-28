//! Work that is shared among threads: a crew that takes jobs from a queue, pieces of one list, and steps that hand their
//! results on.

use std::any::Any;
use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, RwLock};
use std::thread::{self, JoinHandle};

type Job = Box<dyn FnOnce() + Send + 'static>;

/// Threads that do whatever they are given, in the order in which it comes.
struct Crew {
    jobs: Option<SyncSender<Job>>,
    workers: Vec<JoinHandle<usize>>,
}

/// What comes out of a job, once it is done.
struct Outcome<T> {
    slot: Arc<(Mutex<Option<thread::Result<T>>>, Condvar)>,
}

fn lock<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<T> Outcome<T> {
    fn wait(self) -> Result<T, String> {
        let (slot, done) = &*self.slot;
        let mut result = lock(slot);
        loop {
            match result.take() {
                Some(Ok(value)) => return Ok(value),
                Some(Err(problem)) => return Err(message(problem.as_ref())),
                None => result = done.wait(result).unwrap_or_else(PoisonError::into_inner),
            }
        }
    }
}

fn message(problem: &(dyn Any + Send)) -> String {
    if let Some(text) = problem.downcast_ref::<&str>() {
        (*text).to_string()
    } else if let Some(text) = problem.downcast_ref::<String>() {
        text.clone()
    } else {
        "something went wrong".into()
    }
}

impl Crew {
    fn new(size: NonZeroUsize) -> Crew {
        let (sender, jobs) = mpsc::sync_channel::<Job>(size.get() * 2);
        let jobs = Arc::new(Mutex::new(jobs));
        let worker = |_| {
            let jobs = Arc::clone(&jobs);
            thread::spawn(move || std::iter::from_fn(|| next(&jobs)).map(|job| job()).count())
        };
        Crew { jobs: Some(sender), workers: (0..size.get()).map(worker).collect() }
    }

    fn give<T, F>(&self, job: F) -> Outcome<T>
    where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static,
    {
        let slot = Arc::new((Mutex::new(None), Condvar::new()));
        let outcome = Outcome { slot: Arc::clone(&slot) };
        let job = move || {
            let result = catch_unwind(AssertUnwindSafe(job));
            *lock(&slot.0) = Some(result);
            slot.1.notify_all();
        };
        self.jobs.as_ref().expect("the crew is at work").send(Box::new(job)).expect("the workers wait for jobs");
        outcome
    }
}

fn next(jobs: &Mutex<Receiver<Job>>) -> Option<Job> {
    lock(jobs).recv().ok()
}

impl Drop for Crew {
    fn drop(&mut self) {
        // Without anybody who sends, the workers stop waiting.
        self.jobs = None;
        let done: usize = self.workers.drain(..).filter_map(|worker| worker.join().ok()).sum();
        println!("the crew did {done} jobs");
    }
}

/// Does the same with every part of a list, each part in a thread of its own, and puts the results together.
fn in_parts<T, R, S>(all: &[T], parts: usize, start: S, each: impl Fn(&[T]) -> R + Sync, join: impl Fn(S, R) -> S) -> S
where
    T: Sync,
    R: Send,
{
    let each = &each;
    thread::scope(|scope| {
        let size = all.len().div_ceil(parts).max(1);
        let running: Vec<_> = all.chunks(size).map(|part| scope.spawn(move || each(part))).collect();
        running.into_iter().map(|part| part.join().expect("no part fails")).fold(start, join)
    })
}

fn is_prime(number: u64) -> bool {
    number > 1 && (2..).take_while(|by| by * by <= number).all(|by| !number.is_multiple_of(by))
}

static CHECKED: AtomicU64 = AtomicU64::new(0);

fn limits() -> &'static [u64] {
    static LIMITS: OnceLock<Vec<u64>> = OnceLock::new();
    LIMITS.get_or_init(|| (1..=4).map(|power| 10u64.pow(power)).collect())
}

#[derive(Default)]
struct Board {
    entries: RwLock<BTreeMap<String, u64>>,
    reads: AtomicUsize,
}

impl Board {
    fn write(&self, name: impl Into<String>, value: u64) {
        let mut entries = self.entries.write().unwrap_or_else(PoisonError::into_inner);
        entries.entry(name.into()).and_modify(|known| *known = (*known).max(value)).or_insert(value);
    }

    fn read<R>(&self, with: impl FnOnce(&BTreeMap<String, u64>) -> R) -> R {
        self.reads.fetch_add(1, Ordering::Relaxed);
        with(&self.entries.read().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Three steps, each in a thread of its own, that hand numbers on.
fn pipeline(numbers: impl IntoIterator<Item = u64> + Send + 'static) -> Vec<(u64, u64)> {
    let (first, numbers_in) = mpsc::channel();
    let (second, squares_in) = mpsc::channel();
    thread::spawn(move || numbers.into_iter().try_for_each(|number| first.send(number)));
    thread::spawn(move || {
        for number in numbers_in {
            if second.send((number, number * number)).is_err() {
                break;
            }
        }
    });
    squares_in.into_iter().filter(|(_, square)| square % 3 == 1).collect()
}

pub fn main() {
    let crew = Crew::new(NonZeroUsize::new(3).expect("three is more than none"));
    let board = Arc::new(Board::default());
    let counts: Vec<Outcome<usize>> = limits()
        .iter()
        .map(|&limit| {
            let board = Arc::clone(&board);
            crew.give(move || {
                CHECKED.fetch_add(limit, Ordering::Relaxed);
                let count = (0..limit).filter(|number| is_prime(*number)).count();
                board.write(format!("primes below {limit}"), count as u64);
                count
            })
        })
        .collect();
    let broken = crew.give(|| -> u8 {
        "300".parse().unwrap_or_else(|problem| std::panic::resume_unwind(Box::new(format!("{problem}"))))
    });
    let counts: Result<Vec<usize>, String> = counts.into_iter().map(Outcome::wait).collect();
    println!("{counts:?} after {} numbers", CHECKED.load(Ordering::Relaxed));
    println!("{:?}", broken.wait().map_err(|problem| problem.to_uppercase()));

    let words: Vec<String> =
        ["pear", "fig", "banana", "apple", "cherry", "kiwi"].iter().map(ToString::to_string).collect();
    let longest = in_parts(
        &words,
        4,
        None,
        |part| part.iter().max_by_key(|word| word.len()).cloned(),
        |best: Option<String>, one| match (best, one) {
            (Some(best), Some(one)) if one.len() > best.len() => Some(one),
            (None, one) => one,
            (best, _) => best,
        },
    );
    let letters = in_parts(&words, 2, 0, |part| part.iter().map(String::len).sum::<usize>(), |sum, one| sum + one);
    println!("the longest is {longest:?}, {letters} letters in all");

    println!("{:?}", pipeline(1..=8));
    drop(crew);
    board.read(|entries| entries.iter().for_each(|(name, value)| println!("{name}: {value}")));
    println!("read {} time", board.reads.load(Ordering::Relaxed));
}
