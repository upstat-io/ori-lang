//! Work in which nothing is measured, spread over several cores.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::{Context, Result};

use crate::files;
use crate::measure::Bench;
use crate::tables::Tables;

/// Several benches that work side by side.
pub struct Crew<'a> {
    benches: Vec<Bench<'a>>,
}

impl<'a> Crew<'a> {
    /// Others work on this machine as well, so half of it is left to them. Everything in the folder is lost.
    pub fn new(tables: &'a Tables, launcher: &Path, toolchain: &Path, ori: &Path, folder: &Path) -> Result<Crew<'a>> {
        let number = std::thread::available_parallelism()?.get().div_ceil(2);
        let bench = |at: usize| Bench::new(tables, launcher, toolchain, ori, &folder.join(at.to_string()));
        files::empty(folder)?;
        Ok(Crew { benches: (0..number).map(bench).collect::<Result<_>>()? })
    }

    /// One of them, for what is asked only once.
    pub(crate) fn any(&self) -> &Bench<'a> {
        &self.benches[0]
    }

    /// Does the same with each of the items. What comes of it has their order.
    pub(crate) fn each<T: Sync, R: Send>(
        &self,
        items: &[T],
        work: impl Fn(&Bench, &T) -> Result<R> + Sync,
    ) -> Result<Vec<R>> {
        let next = AtomicUsize::new(0);
        let done: Vec<Mutex<Option<Result<R>>>> = items.iter().map(|_| Mutex::new(None)).collect();
        std::thread::scope(|scope| {
            for bench in &self.benches {
                scope.spawn(|| {
                    while let Some((item, slot)) =
                        Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|at| Some((items.get(at)?, &done[at])))
                    {
                        *slot.lock().expect("nobody else has this one") = Some(work(bench, item));
                    }
                });
            }
        });
        let result =
            |slot: Mutex<Option<Result<R>>>| slot.into_inner().ok().flatten().context("some work was left undone")?;
        done.into_iter().map(result).collect()
    }
}
