//! Finds what is wrong with a program by reading its graph.
//!
//! A check takes a graph and gives its findings as data. How they are shown is not its business.

mod needless;
mod recursion;
mod variables;
mod ways;

pub use needless::Needless;
pub use recursion::endless;
pub use variables::{Finding, Problem, Variables};
