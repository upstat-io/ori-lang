//! Builds the ori that people run.
//!
//! ori shares its front end with rustc, and that front end is only as fast as in rustc if it is built as well as the
//! official one. That takes many times as long as a build to develop with, so it is a command of its own. In the folder
//! `compiler`,
//!
//! ```text
//! cargo run -p ori_dist -- <file>
//! ```
//!
//! puts such an ori into the file. It does so in four steps:
//!
//! 1. ori is built so that it counts how often it comes to each place in its code, and notes when it does so first.
//! 2. This one builds the crates of the [`training`], which use what Rust programs usually use.
//! 3. ori is built again, by what was counted: what runs often is made fast, what runs at about the same time lies
//!    together, and what never runs lies out of its way.
//! 4. The new one builds the same crates. Unless everything that comes out is the same, byte for byte, there is no result.
//!
//! The [`Recipe`] says what is built and how.

mod cargo;
mod counts;
mod files;
mod recipe;
pub mod training;

use std::fs::File;
use std::path::Path;

use anyhow::{Context, Result, ensure};

pub use recipe::Recipe;

use training::Crates;

/// Builds the program as the recipe says and puts it into a file. What it does is said line by line.
pub fn build(recipe: &Recipe, to: &Path, say: &mut dyn FnMut(&str)) -> Result<()> {
    // All of this shows at once and not only after many minutes.
    let folder = to.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    ensure!(folder.is_dir(), "there is no folder {}", folder.display());
    let adder = counts::Adder::find(&recipe.workspace)?;
    let _only_one = alone(&recipe.scratch)?;

    let work = recipe.scratch.join("work");
    files::empty(&work)?;
    let result = steps(recipe, &adder, &work, to, say);
    files::remove(&work)?;
    result
}

/// Makes sure that nobody else works in the folder as long as it is open here.
fn alone(scratch: &Path) -> Result<File> {
    std::fs::create_dir_all(scratch).with_context(|| format!("cannot create {}", scratch.display()))?;
    let folder = File::open(scratch).with_context(|| format!("cannot open {}", scratch.display()))?;
    folder.try_lock().with_context(|| format!("somebody else works in {}", scratch.display()))?;
    Ok(folder)
}

fn steps(recipe: &Recipe, adder: &counts::Adder, work: &Path, to: &Path, say: &mut dyn FnMut(&str)) -> Result<()> {
    let (counts, counted, target) = (work.join("counts"), work.join("counted"), work.join("target"));
    let crates = Crates::write(&recipe.training, &work.join("crates"))?;

    say("building a program that counts how often it comes to each place in its code");
    let counting = work.join("counting");
    files::take(&cargo::build(recipe, &counts::flags_to_count(&counts), &target)?, &counting)?;

    say("letting it work, to see what counts");
    let before = crates.build(&counting, recipe, Some(&counts))?;
    adder.add_up(&counts, before.count(), &counted)?;
    files::remove(&counts)?;

    say("building the program again, by what was counted");
    let program = work.join("program");
    files::take(&cargo::build(recipe, &counts::flags_to_use(&counted), &target)?, &program)?;

    say("comparing what the two make of the same crates");
    before.same_as(&crates.build(&program, recipe, None)?)?;
    std::fs::copy(&program, to).with_context(|| format!("cannot write {}", to.display()))?;
    Ok(())
}
