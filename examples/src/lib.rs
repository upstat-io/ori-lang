//! Small programs that show what ori can do, and what not yet.
//!
//! ori itself decides which is which: every program is built and run, and what comes out is written down. Nobody keeps a list
//! of features by hand that could be wrong.

mod graph;
mod list;
mod machine;
mod ori;
mod scratch;
#[cfg(test)]
mod tests;

use std::fs;

use anyhow::{Context, Result, bail};
use graph::{Function, Graph};
use list::{Example, List, Missing, Picture};
use machine::Instruction;
pub use ori::Ori;
use ori::{Built, EDITION, Ended};
use serde::Serialize;

/// Everything that the website shows of ori at work.
#[derive(Serialize)]
pub struct Made {
    /// The version of ori that has made it.
    ori: String,
    /// What to type before the name of a program, so that ori builds it.
    command: String,
    /// The lines that every program without `std` begins with.
    head: &'static str,
    rustc: ForRustc,
    examples: Vec<Tried>,
    missing: Vec<Lacks>,
    pictures: Vec<Drawn>,
}

/// What a program without `std` needs besides, so that rustc builds it as well.
#[derive(Serialize)]
struct ForRustc {
    /// What to type before its name.
    command: &'static str,
    /// What to write below it.
    adds: &'static str,
}

/// What ori cannot do yet, whatever the program.
#[derive(Serialize)]
struct Lacks {
    title: String,
    comes: String,
}

#[derive(Serialize)]
struct Tried {
    name: String,
    title: String,
    source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    named: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    comes: Option<String>,
    #[serde(flatten)]
    outcome: Outcome,
}

/// What became of an example.
#[derive(Serialize)]
#[serde(tag = "outcome", rename_all = "lowercase")]
enum Outcome {
    /// It was built and has run. A negative status is the signal that ended it.
    Runs { status: i32, prints: String },
    /// It needs something that ori cannot do yet.
    Refused { says: String },
    /// It has a mistake, and ori says which.
    Wrong { says: String },
}

/// A function on its way through the compiler.
#[derive(Serialize)]
struct Drawn {
    name: String,
    /// The whole program that it stands in, and the status with which that ends.
    program: String,
    status: i32,
    /// The function itself.
    source: String,
    graph: Graph,
    machine: Vec<Instruction>,
}

impl Made {
    /// The file that the website takes it from.
    pub fn text(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(self)? + "\n")
    }
}

const HEAD: &str = include_str!("head.rs");

/// How ori begins when something is missing in it and not in the program.
const REFUSED: &str = "error: ori does not support ";

/// A panic only stops ori's programs for now, so ori does not ask what it is to do. rustc does, and the `core` that comes with
/// it is built for unwinding, so it wants a function for that, which nothing ever calls here.
const FOR_RUSTC: ForRustc =
    ForRustc { command: "rustc --edition 2024 -C panic=abort", adds: include_str!("for_rustc.rs") };

fn is_without_std(source: &str) -> bool {
    source.starts_with("#![no_std]")
}

/// Whether a program begins with the lines of all others. Which functions of the C library it takes is its own.
fn begins_alike(source: &str) -> bool {
    source.starts_with(HEAD.trim_end().trim_end_matches('}'))
}

/// Builds and runs all examples.
pub fn make(ori: &Ori) -> Result<Made> {
    let list = List::read()?;
    let examples = list.example.into_iter().map(|example| {
        let name = example.name.clone();
        tried(ori, example).with_context(|| format!("the example {name}"))
    });
    let pictures = list.picture.into_iter().map(|picture| {
        let name = picture.name.clone();
        drawn(ori, picture).with_context(|| format!("the picture {name}"))
    });
    let missing = list.missing.into_iter().map(|missing| lacks(ori, missing));
    Ok(Made {
        ori: ori.version()?,
        command: ori::command(),
        head: HEAD,
        rustc: FOR_RUSTC,
        examples: examples.collect::<Result<_>>()?,
        missing: missing.collect::<Result<_>>()?,
        pictures: pictures.collect::<Result<_>>()?,
    })
}

fn tried(ori: &Ori, example: Example) -> Result<Tried> {
    let path = list::source(&example.name);
    let source = fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
    if is_without_std(&source) && !begins_alike(&source) {
        bail!("it begins with other lines than the programs beside it, which are those of src/head.rs");
    }
    let outcome = match ori.build(&path, &EDITION)? {
        Built::Program(program) => ran(&example, program.run()?)?,
        Built::Refused(says) => refused(&example, says)?,
    };
    let Example { name, title, named, comes, .. } = example;
    Ok(Tried { name, title, source, named, comes, outcome })
}

fn ran(example: &Example, ended: Ended) -> Result<Outcome> {
    if let Some(code) = &example.wrong {
        bail!("it has the mistake {code}, and ori has built it");
    }
    let status = ended.status.unwrap_or_else(|signal| -signal);
    if (status, &ended.prints) != (example.ends, &example.prints) {
        bail!(
            "it ends with {status} and prints {:?} instead of {} and {:?}",
            ended.prints,
            example.ends,
            example.prints
        );
    }
    Ok(Outcome::Runs { status, prints: ended.prints })
}

fn refused(example: &Example, says: String) -> Result<Outcome> {
    match (&example.wrong, &example.comes) {
        (Some(code), _) if says.starts_with(&format!("error[{code}]")) => Ok(Outcome::Wrong { says }),
        (None, Some(_)) if says.starts_with(REFUSED) => Ok(Outcome::Refused { says }),
        _ => bail!("ori refuses it with something else than was expected:\n{says}"),
    }
}

/// Fails as soon as ori can do it.
fn lacks(ori: &Ori, Missing { title, asks, comes }: Missing) -> Result<Lacks> {
    match ori.build(&list::source("fibonacci"), &asks)? {
        Built::Refused(says) if says.starts_with(REFUSED) => Ok(Lacks { title, comes }),
        Built::Refused(says) => bail!("{title}: ori refuses {asks:?} with something else than was expected:\n{says}"),
        Built::Program(_) => bail!("{title}: ori does not refuse {asks:?} any more"),
    }
}

fn drawn(ori: &Ori, picture: Picture) -> Result<Drawn> {
    let path = list::source(&picture.program);
    let whole = fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
    let (begins, source) = function(&whole, &picture.function)
        .with_context(|| format!("{} has no function {}", path.display(), picture.function))?;
    let Built::Program(program) = ori.build(&path, &picture.options)? else { bail!("ori refuses its program") };
    let Ok(status) = program.run()?.status else { bail!("its program does not come to its end") };
    let Function { symbol, graph } = Function::read(&program.graph(), &picture.function, begins)?;
    let machine = machine::read(&program.object(), &symbol)?;
    let source = source.to_string();
    Ok(Drawn { name: picture.name, program: whole, status, source, graph, machine })
}

/// The text of a function and where it begins. Its braces count, so none may stand in a text or a comment.
fn function<'s>(source: &'s str, name: &str) -> Option<(usize, &'s str)> {
    let begins = source.find(&format!("fn {name}("))?;
    let mut depth = 0;
    let ends = source[begins..].char_indices().find_map(|(at, c)| {
        depth += i32::from(c == '{') - i32::from(c == '}');
        (c == '}' && depth == 0).then_some(begins + at + 1)
    })?;
    Some((begins, &source[begins..ends]))
}
