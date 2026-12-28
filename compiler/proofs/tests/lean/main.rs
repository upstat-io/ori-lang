//! Runs Lean on what is proven about the compiler, and the compiler's own code beside it.
//!
//! The proofs stand in `Ori/`. Each file there says in its first lines which part of the compiler it is about, what is
//! modelled and what is not. `Answers.lean` says what the definitions give for some case, and the tests here ask the Rust
//! code the same.
//!
//! `Ori.lean` says what the lines with `@contract` in the comments mean, here and in the compiler.

#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

mod agrees;
mod cases;
mod lean;
mod own;
mod programs;
mod tree;
