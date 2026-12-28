//! Makes a program of an object file by calling a linker, with the arguments that rustc gives to it for the same purpose.

use std::ffi::{OsStr, OsString};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use rustc_attr_ir::NativeLibKind;
use rustc_crate_store::NativeLib;
use rustc_errors::DiagDecorator;
use rustc_hir::CRATE_HIR_ID;
use rustc_middle::ty::TyCtxt;
use rustc_session::Session;
use rustc_session::config::Strip;
use rustc_session::lint::builtin::LINKER_MESSAGES;
use rustc_session::search_paths::PathKind;
use rustc_target::spec::{Cc, LinkerFlavor, Lld, RelocModel, RelroLevel};

/// The program that links: `cc`, or the one that the command line names.
pub struct Linker {
    path: PathBuf,
    /// Whether it takes the arguments itself. Otherwise it is a C compiler, which passes them on to its own linker.
    is_direct: bool,
    /// Whether it is LLVM's linker for all systems, which has to be told for which of them it works.
    is_for_all: bool,
}

/// What came of calling a linker.
pub struct Linked {
    linker: PathBuf,
    command: Command,
    output: io::Result<Output>,
}

impl Linker {
    /// As for rustc, its name tells what kind of linker it is. Ends the session if there is none in it.
    pub fn of(sess: &Session) -> Linker {
        let path = sess.opts.cg.linker.clone().unwrap_or_else(|| "cc".into());
        let Some(name) = path.file_stem().and_then(OsStr::to_str) else {
            sess.dcx().fatal("couldn't extract file stem from specified linker");
        };
        let flavor = sess.target.linker_flavor.with_linker_hints(name);
        let is_direct = matches!(flavor, LinkerFlavor::Gnu(Cc::No, _));
        let is_for_all = matches!(flavor, LinkerFlavor::Gnu(Cc::No, Lld::Yes));
        Linker { path, is_direct, is_for_all }
    }

    /// Links an object file and the libraries that the crate names.
    pub fn link(self, tcx: TyCtxt<'_>, object: &Path, program: &Path) -> Linked {
        let mut command = Command::new(&self.path);
        // The linker's messages become part of ours, which are in English.
        command.env("LC_ALL", "C");
        if self.is_for_all {
            command.args(["-flavor", "gnu"]);
        }
        let mut arguments = Arguments { all: vec![], is_direct: self.is_direct };
        arguments.add_all(tcx, object, program);
        let output = command.args(arguments.all).output();
        Linked { linker: self.path, command, output }
    }
}

impl Linked {
    /// Whether there is a program now.
    pub fn is_done(&self) -> bool {
        self.output.as_ref().is_ok_and(|output| output.status.success())
    }

    /// Passes on what the linker has said. Ends the session if it has failed.
    pub fn tell(self, tcx: TyCtxt<'_>) {
        let Linked { linker, command, output } = self;
        let Output { status, stdout, stderr } = output.unwrap_or_else(|error| {
            let what = match error.kind() {
                ErrorKind::NotFound => format!("linker `{}` not found", linker.display()),
                _ => format!("could not exec the linker `{}`", linker.display()),
            };
            tcx.dcx().struct_fatal(what).with_note(error.to_string()).emit()
        });
        let (stdout, stderr) = (String::from_utf8_lossy(&stdout), String::from_utf8_lossy(&stderr));
        if !status.success() {
            let mut error = tcx.dcx().struct_fatal(format!("linking with `{}` failed: {status}", linker.display()));
            error.note(format!("{command:?}"));
            error.note(format!("{stderr}{stdout}"));
            if stderr.contains("undefined reference to") {
                error.note("some `extern` functions couldn't be found; some native libraries may need to be installed or have their path specified");
                error.note("use the `-l` flag to specify native libraries to link");
            }
            error.emit();
        }
        for (name, said) in [("stderr", stderr), ("stdout", stdout)] {
            let said = said.trim_end();
            if !said.is_empty() {
                let message = format!("linker {name}: {}", said.strip_prefix("warning: ").unwrap_or(said));
                let decorate = DiagDecorator(|warning| {
                    warning.primary_message(message);
                });
                tcx.emit_node_lint(LINKER_MESSAGES, CRATE_HIR_ID, decorate);
            }
        }
    }
}

struct Arguments {
    all: Vec<OsString>,
    is_direct: bool,
}

impl Arguments {
    /// Adds an argument that means the same to a C compiler and to a linker.
    fn add(&mut self, argument: impl Into<OsString>) {
        self.all.push(argument.into());
    }

    /// Adds an argument that only a C compiler understands.
    fn for_compiler(&mut self, argument: &str) {
        if !self.is_direct {
            self.add(argument);
        }
    }

    /// Adds an argument that only a linker understands, in one or more parts.
    fn for_linker(&mut self, parts: &[&str]) {
        if self.is_direct {
            self.all.extend(parts.iter().map(OsString::from));
        } else if parts.iter().any(|part| part.contains(',')) {
            // A comma would end the part.
            self.all.extend(parts.iter().flat_map(|part| ["-Xlinker".into(), part.into()]));
        } else {
            self.add(format!("-Wl,{}", parts.join(",")));
        }
    }

    fn add_all(&mut self, tcx: TyCtxt<'_>, object: &Path, program: &Path) {
        let (sess, options) = (tcx.sess, &tcx.sess.opts.cg);
        self.for_compiler("-m64");
        self.all.extend(sess.opts.unstable_opts.pre_link_args.iter().map(OsString::from));
        self.add(object);
        self.for_linker(&["--as-needed"]);
        self.add_libraries(tcx);
        // What follows on the line may be a library that a C compiler adds by itself.
        self.for_linker(&["-Bdynamic"]);
        self.for_linker(&["-z", "noexecstack"]);
        for path in sess.target_filesearch().search_paths(PathKind::Native) {
            self.add("-L");
            self.add(&*path.dir);
        }
        self.add("-o");
        self.add(program);
        if !sess.link_dead_code() {
            self.for_linker(&["--gc-sections"]);
        }
        match sess.relocation_model() {
            RelocModel::Pic | RelocModel::Pie => self.add("-pie"),
            // A linker does that anyway.
            _ => self.for_compiler("-no-pie"),
        }
        match options.relro_level.unwrap_or(sess.target.relro_level) {
            RelroLevel::Full => self.for_linker(&["-z", "relro", "-z", "now"]),
            RelroLevel::Partial => self.for_linker(&["-z", "relro"]),
            RelroLevel::Off => self.for_linker(&["-z", "norelro"]),
            RelroLevel::None => {}
        }
        match options.strip {
            Strip::None => {}
            Strip::Debuginfo => self.for_linker(&["--strip-debug"]),
            Strip::Symbols => self.for_linker(&["--strip-all"]),
        }
        if !options.default_linker_libraries {
            self.for_compiler("-nodefaultlibs");
        }
        // An empty one means nothing. Some linkers would look for a file without a name.
        self.all.extend(options.link_args.iter().filter(|argument| !argument.is_empty()).map(OsString::from));
    }

    /// Adds what names all libraries of the crate.
    fn add_libraries(&mut self, tcx: TyCtxt<'_>) {
        let libraries = super::libraries(tcx);
        // One library may need another that is named before it. In a group the linker goes on looking until nothing is
        // missing. What the program itself says to the linker in between keeps its place, and may well begin a group.
        let is_group = libraries.len() > 1 && libraries.iter().all(|library| library.kind != NativeLibKind::LinkArg);
        if is_group {
            self.for_linker(&["--start-group"]);
        }
        libraries.iter().for_each(|library| self.add_library(tcx, library));
        if is_group {
            self.for_linker(&["--end-group"]);
        }
    }

    fn add_library(&mut self, tcx: TyCtxt<'_>, library: &NativeLib) {
        let refuse =
            |kind: &str| -> ! { tcx.dcx().fatal(format!("ori does not support libraries of the kind `{kind}` yet")) };
        let name = library.name.as_str();
        let named = format!("-l{}{name}", if library.verbatim == Some(true) { ":" } else { "" });
        match library.kind {
            NativeLibKind::Static { whole_archive: Some(true), .. } => {
                self.for_linker(&["-Bstatic"]);
                self.for_linker(&["--whole-archive"]);
                self.add(named);
                self.for_linker(&["--no-whole-archive"]);
            }
            NativeLibKind::Static { .. } => {
                self.for_linker(&["-Bstatic"]);
                self.add(named);
            }
            NativeLibKind::Dylib { as_needed: Some(false) } => {
                self.for_linker(&["-Bdynamic"]);
                self.for_linker(&["--no-as-needed"]);
                self.add(named);
                self.for_linker(&["--as-needed"]);
            }
            NativeLibKind::Dylib { .. } | NativeLibKind::Unspecified => {
                self.for_linker(&["-Bdynamic"]);
                self.add(named);
            }
            NativeLibKind::LinkArg if library.verbatim == Some(true) => self.add(name),
            NativeLibKind::LinkArg => self.for_linker(&[name]),
            NativeLibKind::RawDylib { .. } => refuse("raw-dylib"),
            NativeLibKind::Framework { .. } => refuse("framework"),
            NativeLibKind::WasmImportModule => refuse("wasm-import-module"),
        }
    }
}
