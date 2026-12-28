//! Passes: each takes a graph and gives a new one.
//!
//! A pass only reads columns and only writes columns. It knows no other pass, and which ones run, in which order, is a
//! list of names. What it does not change is not written again: the graph that it gives can share whole tables with the one
//! that it was given, or be the same.
//!
//! The compiler runs them on each function as it comes. The program of this crate runs them on the graphs in a file.

use std::fmt;

use ori_graph::{Graph, GraphRef};

mod prune;

pub struct Pass {
    pub name: &'static str,
    pub about: &'static str,
    pub start: fn() -> Box<dyn Run>,
}

/// A pass at work on one function after another. What memory it needs for that it can keep.
pub trait Run: Send {
    /// What becomes of a graph. `new` is empty, and there is room in it for whatever changes.
    fn run<'g>(&mut self, old: &GraphRef<'g>, new: &'g mut Graph) -> GraphRef<'g>;
}

/// Every pass there is.
pub const PASSES: &[Pass] = &[Pass {
    name: "prune",
    about: "removes everything that no result depends on",
    start: || Box::new(prune::Prune::default()),
}];

/// What runs unless something else is asked for.
pub const USUAL: &[&str] = &["prune"];

#[derive(Debug, PartialEq, Eq)]
pub struct UnknownPass(pub String);

impl fmt::Display for UnknownPass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "there is no pass `{}`, only {}", self.0, described())
    }
}

/// Every pass there is and what it does, for people.
pub fn described() -> String {
    let each: Vec<String> = PASSES.iter().map(|pass| format!("`{}`, which {}", pass.name, pass.about)).collect();
    each.join(", and ")
}

impl std::error::Error for UnknownPass {}

/// Passes that run one after another.
pub struct Sequence {
    /// Each with room for what it changes. What later ones give can refer to that.
    passes: Vec<(Box<dyn Run>, Graph)>,
}

impl Sequence {
    pub fn new(names: &[&str]) -> Result<Sequence, UnknownPass> {
        let find = |name: &&str| {
            let pass = PASSES.iter().find(|pass| pass.name == *name).ok_or_else(|| UnknownPass(name.to_string()))?;
            Ok(((pass.start)(), Graph::default()))
        };
        Ok(Sequence { passes: names.iter().map(find).collect::<Result<_, _>>()? })
    }

    /// What becomes of a function. It lies here until the next one comes.
    ///
    /// @contract prune.program implements
    pub fn run<'s>(&'s mut self, graph: &GraphRef<'s>) -> GraphRef<'s> {
        self.passes.iter_mut().fold(*graph, |graph, (pass, new)| {
            new.clear();
            pass.run(&graph, new)
        })
    }
}
