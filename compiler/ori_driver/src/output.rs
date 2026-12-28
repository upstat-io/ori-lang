//! Writes the files that were asked for.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, Once, PoisonError};

use ori_graph::Module;
use ori_link::{Functions, Program, object};
use rustc_errors::timings::TimingSection;
use rustc_middle::ty::TyCtxt;
use rustc_session::Session;
use rustc_session::config::{CrateType, OutFileName, OutputType};
use rustc_session::output::out_filename;
use rustc_span::def_id::LOCAL_CRATE;

use crate::link::{self, Linked, Linker};

/// A file or a folder that could not be written.
struct Unwritten {
    path: PathBuf,
    error: io::Error,
}

/// Whether somebody wants to see the steps between the source and the result.
pub fn needs_graphs(sess: &Session) -> bool {
    sess.opts.cg.save_temps && !sess.opts.unstable_opts.no_codegen
}

/// Writes the graphs of all functions into a file of their own.
pub fn write_graphs(tcx: TyCtxt<'_>, graphs: &Module) {
    let path = tcx.output_filenames(()).with_extension("graph");
    graphs.save(&path).map_err(at(&path)).unwrap_or_else(|unwritten| cannot_write(tcx, unwritten));
}

/// Whether any file is asked for that has machine code in it.
pub fn needs_code(sess: &Session) -> bool {
    !sess.opts.unstable_opts.no_codegen
        && [OutputType::Object, OutputType::Exe].iter().any(|kind| asks_for(sess, *kind))
}

fn asks_for(sess: &Session, kind: OutputType) -> bool {
    sess.opts.output_types.contains_key(&kind)
}

/// Writes every file that has machine code in it. `made` is the program, if there is one already that these functions are
/// in. Gives back the program that was written, unless another linker has made it. If `changes` is set, single functions in
/// it can be replaced for the next time.
pub fn write(tcx: TyCtxt<'_>, functions: &Functions, made: Option<Program>, changes: bool) -> Option<Program> {
    let (sess, outputs) = (tcx.sess, tcx.output_filenames(()));
    if !needs_code(sess) {
        return None;
    }
    if asks_for(sess, OutputType::Object) {
        let path = outputs.path(OutputType::Object);
        deliver(tcx, OutputType::Object, &object_file(tcx, functions), &path);
        tell(tcx, OutputType::Object, &path);
    }
    if asks_for(sess, OutputType::Exe) {
        if sess.opts.cg.save_temps {
            let step = outputs.temp_path_for_cgu(OutputType::Object, "ori");
            deliver(tcx, OutputType::Object, &object_file(tcx, functions), &OutFileName::Real(step));
        }
        return program(tcx, functions, made, changes);
    }
    None
}

fn object_file(tcx: TyCtxt<'_>, functions: &Functions) -> Vec<u8> {
    object(functions, link::START, tcx.sess.link_dead_code())
}

fn program(tcx: TyCtxt<'_>, functions: &Functions, made: Option<Program>, changes: bool) -> Option<Program> {
    let timing = tcx.sess.timings.section_guard(tcx.dcx(), TimingSection::Linking);
    let out = out_filename(tcx.sess, CrateType::Executable, tcx.output_filenames(()), tcx.crate_name(LOCAL_CRATE));
    let place = match &out {
        // Something like `/dev/null` is written to and not replaced.
        OutFileName::Real(path) if path.metadata().map_or(true, |known| known.is_file()) => Some(path.as_path()),
        _ => None,
    };
    let (program, written) = tcx.sess.time("link", || {
        let program = made.or_else(|| link::alone(tcx, functions, changes));
        let written = match (&program, place) {
            (Some(_), None) => Ok((None, None)),
            _ => make(tcx, functions, program.as_ref(), place),
        };
        (program, written)
    });
    // Nobody may be reading what is said from here on, and that would end this process at once. So it must have nothing
    // left to remove by now.
    let (by_other, linked) = written.unwrap_or_else(|unwritten| cannot_write(tcx, unwritten));
    if let Some(linked) = linked {
        linked.tell(tcx);
    }
    drop(timing);
    let bytes = program.as_ref().map(Program::bytes).or(by_other.as_deref());
    if let Some(bytes) = bytes.filter(|_| place.is_none()) {
        deliver(tcx, OutputType::Exe, bytes, &out);
    }
    tell(tcx, OutputType::Exe, &out);
    program
}

/// Puts the program next to where it belongs and then there in one step. Whoever runs or reads the old one in the
/// meantime is not disturbed. If it is not finished, another linker makes it. Gives back what that has said, and the
/// program that it has made if there is no place for it.
fn make(
    tcx: TyCtxt<'_>,
    functions: &Functions,
    finished: Option<&Program>,
    place: Option<&Path>,
) -> Result<(Option<Vec<u8>>, Option<Linked>), Unwritten> {
    let near = match place.and_then(|path| path.parent()) {
        Some(folder) if folder.as_os_str().is_empty() => PathBuf::from("."),
        Some(folder) => folder.into(),
        None => std::env::temp_dir(),
    };
    remove_when_interrupted();
    let folder = {
        // Until everything that this process writes is there, nobody removes any of it.
        let mut unfinished = unfinished();
        // Each compiler gets a folder of its own, however many of them run side by side. It is gone again at the end,
        // also if the session ends early.
        let folder = tempfile::Builder::new().prefix("ori").tempdir_in(&near).map_err(at(&near))?;
        *unfinished = folder.path().into();
        folder
    };
    let made = make_in(folder.path(), tcx, functions, finished, place);
    // Whoever ends the compiler takes the files away from under it, which is no mistake that anybody has to hear of. The
    // lock is not free any more then, and this goes no further.
    drop(unfinished());
    made
}

/// The folder with files that are not finished yet, or the last one that there was.
fn unfinished() -> MutexGuard<'static, PathBuf> {
    static UNFINISHED: Mutex<PathBuf> = Mutex::new(PathBuf::new());
    UNFINISHED.lock().unwrap_or_else(PoisonError::into_inner)
}

fn make_in(
    folder: &Path,
    tcx: TyCtxt<'_>,
    functions: &Functions,
    finished: Option<&Program>,
    place: Option<&Path>,
) -> Result<(Option<Vec<u8>>, Option<Linked>), Unwritten> {
    let linker = finished.is_none().then(|| Linker::of(tcx.sess));
    let file = folder.join("program");
    let mut linked = None;
    if let Some(program) = finished {
        let written = OpenOptions::new().write(true).create_new(true).mode(0o777).open(&file);
        written.and_then(|mut file| file.write_all(program.bytes())).map_err(at(&file))?;
    }
    if let Some(linker) = linker {
        let path = folder.join("program.o");
        fs::write(&path, object_file(tcx, functions)).map_err(at(&path))?;
        let outcome = linker.link(tcx, &path, &file);
        if !outcome.is_done() {
            return Ok((None, Some(outcome)));
        }
        linked = Some(outcome);
    }
    match place {
        Some(path) => fs::rename(&file, path).map_err(at(path)).map(|()| (None, linked)),
        None => fs::read(&file).map_err(at(&file)).map(|program| (Some(program), linked)),
    }
}

/// Removes unfinished files if somebody ends the compiler before it is done with them, as with Ctrl-C.
fn remove_when_interrupted() {
    /// The linker may still be at work and add something while the rest is removed.
    const TRIES: usize = 10;
    static IS_PREPARED: Once = Once::new();
    IS_PREPARED.call_once(|| {
        let handler = ctrlc::set_handler(|| {
            let folder = unfinished();
            // If it stays all the same, there is nobody left to tell.
            let _ = (0..TRIES).any(|_| fs::remove_dir_all(&*folder).is_ok());
            std::process::exit(1);
        });
        handler.expect("nothing else in this process waits for these signals");
    });
}

/// Tells whoever has asked for messages as JSON, as Cargo does, that a file is there.
fn tell(tcx: TyCtxt<'_>, kind: OutputType, file: &OutFileName) {
    if let OutFileName::Real(path) = file
        && tcx.sess.opts.json_artifact_notifications
    {
        tcx.dcx().emit_artifact_notification(path, kind.shorthand());
    }
}

fn deliver(tcx: TyCtxt<'_>, kind: OutputType, bytes: &[u8], to: &OutFileName) {
    if to.is_tty() {
        let kind = kind.shorthand();
        tcx.dcx().fatal(format!(
            "option `-o` or `--emit` is used to write binary output type `{kind}` to stdout, but stdout is a tty"
        ));
    }
    let written = match to {
        OutFileName::Real(path) => fs::write(path, bytes),
        OutFileName::Stdout => io::stdout().write_all(bytes),
    };
    written.map_err(at(to.as_path())).unwrap_or_else(|unwritten| cannot_write(tcx, unwritten));
}

/// Says where it was that something went wrong.
fn at(path: &Path) -> impl FnOnce(io::Error) -> Unwritten {
    |error| Unwritten { path: path.into(), error }
}

fn cannot_write(tcx: TyCtxt<'_>, Unwritten { path, error }: Unwritten) -> ! {
    tcx.dcx().fatal(format!("could not write output to {}: {error}", path.display()))
}
