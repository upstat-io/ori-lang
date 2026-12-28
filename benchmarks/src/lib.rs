//! Measures ori against rustc on the tasks of Rosetta Code.

pub mod cli;
pub mod counters;
pub mod crew;
pub mod files;
pub mod git;
pub mod import;
pub mod judge;
pub mod large;
pub mod launch;
pub mod machine;
pub mod measure;
pub mod messages;
pub mod ori;
pub mod outcome;
pub mod process;
pub mod programs;
pub mod records;
pub mod remote;
pub mod report;
pub mod run;
pub mod sandbox;
pub mod source;
pub mod stay;
pub mod tables;
pub mod threads;
pub mod trace;
pub mod tried;
pub mod trying;
pub mod turns;

// It tells which line a token stands in only if somebody asks for that with a feature.
use proc_macro2 as _;
