//! Makes a program of the crate's machine code.
//!
//! ori does that alone if nothing about the program is unusual. For all others it asks `cc`, which finds the system's own
//! linker, or the linker that the command line names. LLVM's linker is never asked for otherwise.

mod alone;
mod cc;

use rustc_attr_parsing::eval_config_entry;
use rustc_crate_store::NativeLib;
use rustc_middle::ty::TyCtxt;
use rustc_span::def_id::LOCAL_CRATE;

pub use alone::{files, link as alone};
pub use cc::{Linked, Linker};

/// The function that a C program starts with. The system's own code calls it.
pub const START: &str = "main";

/// The libraries that the crate names, in their order.
fn libraries(tcx: TyCtxt<'_>) -> Vec<&NativeLib> {
    let is_wanted =
        |library: &&NativeLib| library.cfg.as_ref().is_none_or(|cfg| eval_config_entry(tcx.sess, cfg).as_bool());
    let mut libraries: Vec<&NativeLib> = tcx.native_libraries(LOCAL_CRATE).iter().filter(is_wanted).collect();
    libraries.dedup_by_key(|library| (library.name, library.kind, library.verbatim));
    libraries
}
