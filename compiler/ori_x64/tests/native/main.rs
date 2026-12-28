//! Machine code does what the graph says.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

mod deep;
mod driver;
mod ends;
mod expressions;
mod frames;
mod numbers;
mod programs;
