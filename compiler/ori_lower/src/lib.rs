//! From the front end's result, a syntax tree with names and types resolved, to graphs.
//!
//! A function goes through these steps:
//!
//! - [`Lowering::lower`] lists what in it this compiler cannot handle yet. If there is nothing, it builds the graph.
//! - [`check_safety`] reports unsafe operations outside of `unsafe`.
//! - [`check_constness`] reports calls that a constant function must not make.
//!
//! What is not supported and what is unsafe counts also in code that can never run. The graph only holds what can, and
//! only that matters to the last step.

mod assigned;
mod bounds;
mod calls;
mod constness;
mod failure;
mod lower;
mod places;
mod safety;
mod support;
mod types;

pub use calls::Call;
pub use constness::check_constness;
pub use lower::{Lowered, Lowering};
pub use safety::check_safety;
pub use support::Unsupported;
pub use types::symbol;
