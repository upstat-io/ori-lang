//! Tries the published programs with rustc, to find out what [`Tried`] holds.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};

use crate::crew::Crew;
use crate::measure::Bench;
use crate::programs::{self, Listed};
use crate::records::Task;
use crate::tables::Collection;
use crate::tried::Tried;

/// Tries all published programs in the folder.
pub fn find(crew: &Crew, published: &Path, place: &str, collection: &Collection, tasks: &[Task]) -> Result<Tried> {
    let listed = programs::list(published, tasks)?;
    let editions = crew.each(&listed, |bench, program| edition_of(bench, program, &collection.editions))?;
    let edition = listed.into_iter().map(|program| program.name).zip(editions).collect();
    let mut tried = Tried { rustc: crew.any().rustc()?, edition, unfit: BTreeMap::new() };
    let programs = programs::published(published, place, collection, tasks, &tried)?;
    let reasons = crew.each(&programs, |bench, program| bench.unfit(program))?;
    let reasons = programs.iter().map(|program| program.id.to_string()).zip(reasons);
    tried.unfit = reasons.filter(|(_, reasons)| !reasons.is_empty()).collect();
    Ok(tried)
}

/// The first edition with which the program builds. If there is none, the one with the fewest errors, since these come
/// nearest to what the program really lacks.
fn edition_of(bench: &Bench, program: &Listed, editions: &[String]) -> Result<String> {
    let text = program.text()?;
    let mut best: Option<(usize, &String)> = None;
    for edition in editions {
        let errors = bench.errors(&text, edition)?.len();
        if best.is_none_or(|(fewest, _)| errors < fewest) {
            best = Some((errors, edition));
        }
        if errors == 0 {
            break;
        }
    }
    let (_, edition) = best.context("the settings name no edition")?;
    Ok(edition.clone())
}
