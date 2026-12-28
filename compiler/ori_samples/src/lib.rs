//! Random programs for tests: what they do, step by step, and the graph made from them.
//!
//! They have branches, loops, labels and early exits, and variables that hold a byte. Every test that needs programs
//! takes them from here, so that each part of the compiler meets the same variety. For a whole compiler there are larger
//! ones as Rust [`source`].

mod program;
mod source;
mod steps;
mod to_graph;
mod walk;

pub use program::{Expr, Kind, Program, Random, Stmt, Test, VARIABLES};
pub use source::{Versions, source};
pub use steps::{Act, Step, Steps};
pub use to_graph::to_graph;
pub use walk::{Outcome, walk};
