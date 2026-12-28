//! Runs a graph directly.
//!
//! [`compute`] says what each operation computes, and nothing else in the compiler says so again: running a program,
//! folding constants and checking generated code all rest on it. A [`Machine`] runs whole functions with it, and refuses
//! to go on from a value that is not defined.

mod compute;
mod machine;

pub use compute::compute;
pub use machine::{Machine, Trouble, World};
