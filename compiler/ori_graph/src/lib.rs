//! Programs as one Regionalized Value State Dependence Graph (RVSDG), stored as columns.
//!
//! The graph follows Reissmann, Meyer, Bahmann and Själander, *RVSDG: An Intermediate Representation for Optimizing
//! Compilers* (arXiv 1912.05036). It says what depends on what, not in which order things run:
//!
//! - A **node** computes its outputs from its inputs. An input is always the output of another node or an argument of a
//!   region, so data only flows forward and the graph has no cycles.
//! - A **region** holds nodes and gives results. A choice (gamma) holds one region for each alternative, a loop (theta)
//!   holds its body, and a function (lambda) is the region everything else lies in. The arguments of a loop's region are
//!   the variables that change from round to round, and those of the function's region are its parameters.
//! - A **state** is a value that stands for the outside world and for memory. What has an effect takes the state and
//!   gives a new one, and that alone keeps effects in order.
//!
//! In one point it leaves the paper. There a region only sees its own arguments, and whatever it uses from outside is
//! handed in through every region in between. Here it sees all that has been made around it, as code inside of a block
//! does. A choice cannot change what goes into it, and neither can a loop change what is not one of its variables, so
//! those arguments would all be second names for something that has one already. What is given up is that a region can be
//! understood alone.
//!
//! Everything has a small dense number, and every property is an array indexed by it. [`Graph`] holds one function,
//! with numbers that start at 0. [`Module`] holds a whole crate: the same arrays, with the functions one after another.
//! The file on disk is those arrays as they are, so opening it copies nothing.

mod build;
mod check;
mod columns;
mod file;
mod flow;
mod graph;
mod op;
mod order;
mod print;
mod types;

pub use build::{Builder, Choice, Loop};
pub use check::{Broken, Checker, check};
pub use columns::{Column, Holds, Kept, Plain};
pub use file::{FORMAT, File, Item, ItemKind, ItemTable, Module, ModuleRef, OpenError};
pub use flow::{Block, Exit, Flow, Fork, Left, Round, Slot, Target};
pub use graph::{Def, Event, EventKind, Graph, GraphRef, NONE, Node, Region, Span, Table, Text, Type, Value};
pub use op::Op;
pub use order::{Order, Places};
pub use types::{Kinds, Number, TypeKind};
