//! Makes a program without another linker, in a small part of the time that one takes.
//!
//! This is only for what every linker makes in the same way: the crate's own functions, and functions of the C library.
//! As soon as anything else could be meant, the system's linker gets to decide. It also finds the words for what is wrong.

use std::env;
use std::fs::File;
use std::path::{Path, PathBuf};

use ori_link::{Functions, Library, Program, Wishes, program};
use rustc_attr_ir::NativeLibKind;
use rustc_crate_store::NativeLib;
use rustc_data_structures::memmap::Mmap;
use rustc_middle::ty::TyCtxt;
use rustc_session::Session;
use rustc_session::config::Strip;
use rustc_session::search_paths::PathKind;
use rustc_target::spec::{RelocModel, RelroLevel};

use super::START;

/// The parts of the C library that a crate can name, each with the file that programs load.
const PARTS: [(&str, &str); 2] = [("c", "libc.so.6"), ("m", "libm.so.6")];

/// Where systems keep the libraries for this kind of machine.
const FOLDERS: [&str; 6] =
    ["/lib64", "/usr/lib64", "/lib/x86_64-linux-gnu", "/usr/lib/x86_64-linux-gnu", "/lib", "/usr/lib"];

/// Variables by which somebody tells `cc` or the linker where else to look, or to make something else.
const VARIABLES: [&str; 6] =
    ["COMPILER_PATH", "GCC_EXEC_PREFIX", "GNUTARGET", "LDEMULATION", "LD_RUN_PATH", "LIBRARY_PATH"];

/// The finished program, or nothing if another linker is needed for it. If `changes` is set, single functions in it can
/// be replaced later.
pub fn link(tcx: TyCtxt<'_>, functions: &Functions, changes: bool) -> Option<Program> {
    if !is_usual(tcx.sess) {
        return None;
    }
    #[expect(unsafe_code, reason = "a library is read where it lies, since only a few of its pages are needed")]
    let map = |path: PathBuf| {
        let file = File::open(path).ok()?;
        // SAFETY: whoever renews this library puts a new file in its place. Nobody could write into the one that every
        // program on the machine is running.
        unsafe { Mmap::map(file) }.ok()
    };
    let files = files(tcx)?.into_iter().map(map).collect::<Option<Vec<Mmap>>>()?;
    let libraries = files.iter().map(|file| Library::read(file)).collect::<Option<Vec<Library>>>()?;
    let wishes = Wishes { names: tcx.sess.opts.cg.strip != Strip::Symbols, changes };
    program(functions, START, &libraries, wishes).ok()
}

/// The files of all libraries that the crate names, if there is no doubt about any of them.
pub fn files(tcx: TyCtxt<'_>) -> Option<Vec<PathBuf>> {
    super::libraries(tcx).into_iter().map(|library| file(tcx.sess, library)).collect()
}

/// Whether nobody asks for anything that this cannot do.
fn is_usual(sess: &Session) -> bool {
    let options = &sess.opts.cg;
    options.linker.is_none()
        && options.link_args.is_empty()
        && sess.opts.unstable_opts.pre_link_args.is_empty()
        && !options.default_linker_libraries
        && !sess.link_dead_code()
        && matches!(sess.relocation_model(), RelocModel::Pic | RelocModel::Pie)
        && options.relro_level.unwrap_or(sess.target.relro_level) == RelroLevel::Full
        && VARIABLES.iter().all(|name| env::var_os(name).is_none())
}

/// The file of a library, if there is no doubt about which one is meant.
fn file(sess: &Session, library: &NativeLib) -> Option<PathBuf> {
    let is_shared =
        matches!(library.kind, NativeLibKind::Dylib { as_needed: None | Some(true) } | NativeLibKind::Unspecified);
    if !is_shared || library.verbatim == Some(true) {
        return None;
    }
    let name = library.name.as_str();
    let (_, file) = PARTS.into_iter().find(|(part, _)| *part == name)?;
    // Another one of the same name in the folders that somebody has added would come first.
    let is_in = |folder: &Path| ["so", "a"].iter().any(|kind| folder.join(format!("lib{name}.{kind}")).exists());
    if sess.target_filesearch().search_paths(PathKind::Native).any(|path| is_in(&path.dir)) {
        return None;
    }
    FOLDERS.iter().map(|folder| Path::new(folder).join(file)).find(|path| path.exists())
}
