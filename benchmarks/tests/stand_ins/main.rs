//! Runs the real runner on compilers that only stand in for ori, and on small programs of its own.

#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

mod collection;
mod compilers;
mod figures;
mod others;
mod place;
mod programs;
mod sandbox;
mod staying;
mod threads;
mod turns;
mod whole;
