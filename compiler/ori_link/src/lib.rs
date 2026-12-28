//! From the machine code of a crate to files: object files for another linker, and programs that the system can start.
//!
//! [`Functions`] holds the machine code, with every function and every call under a number. [`object`] makes an object file
//! of it. [`program`] makes a program without the help of another linker, as long as nothing but shared libraries is
//! needed for it.
//!
//! Nothing here touches the file system. The contents of files come in and go out as bytes.

mod functions;
mod image;
mod imports;
mod library;
mod names;
mod object;
mod program;

pub use functions::Functions;
pub use library::Library;
pub use object::object;
pub use program::{Obstacle, Program, Wishes, program};
