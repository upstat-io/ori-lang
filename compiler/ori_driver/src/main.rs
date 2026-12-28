//! The `ori` command. It takes rustc's command line, so whatever can call rustc can call it.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use rustc_errors::FatalError;
use rustc_interface::util;
use rustc_session::config::{self, ErrorOutputType};
use rustc_session::{EarlyDiagCtxt, Session};

use build::build;
use job::Job;
use sources::Sources;
use stay::stay;

mod arguments;
mod build;
mod compile;
mod crash;
mod explanations;
mod job;
mod libraries;
mod link;
mod missing;
mod output;
mod questions;
mod report;
mod requests;
mod sources;
mod stay;
mod threads;

/// Compiling asks for memory all the time, and this allocator, which rustc uses as well, answers faster than the system's.
#[global_allocator]
static ALLOCATOR: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

/// The allocator's settings. It reads them from this name before anything asks for memory.
///
/// Left alone it has several pools for each core, and what a thread gives back to one of them nobody else can use. Then
/// every step of the front end takes new memory, while that of the step before lies unused in another pool. A single one
/// takes an eighth less, and threads do not wait for it more often: each has a stock of its own for whatever is small.
#[expect(unsafe_code, reason = "the name is the only way to it that does not cost a look at the environment")]
// SAFETY: the allocator declares it as a pointer to a text that ends in a zero, and nothing else has this name.
#[unsafe(export_name = "_rjem_malloc_conf")]
static SETTINGS_OF_ALLOCATOR: &[u8; 10] = b"narenas:1\0";

/// How much stack each thread may use, in bytes. The front end calls itself for whatever lies inside of something else,
/// so code that is nested deeply needs much of it. What is not used costs nothing.
const STACK: usize = 256 * 1024 * 1024;

fn main() -> ExitCode {
    end_with_the_reader();
    crash::explain();
    match rustc_errors::catch_fatal_errors(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

/// Lets the compiler end quietly when nobody reads what it says any more, as `head` does once it has seen enough. That is
/// what happens to a program unless it asks for something else, which Rust does for every program before it begins.
#[expect(unsafe_code, reason = "the standard library has no words for it")]
fn end_with_the_reader() {
    // SAFETY: no handler is set that could be called at a bad moment, and nobody else in this process has asked for one.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
}

/// Does what the command line asks for.
fn run() {
    let mut early = EarlyDiagCtxt::new(ErrorOutputType::default());
    let arguments = arguments::given(&early);
    let matches = arguments::parse(&early, &arguments);
    let help = questions::help(&matches, !arguments.is_empty());
    if let Some(help) = &help {
        show(help);
    } else if matches.opt_present("version") {
        return show(&questions::version(matches.opt_present("verbose")));
    }
    arguments::check_name_of_output(&early, &matches, &arguments);

    let libraries = matches.opt_str("sysroot").map(PathBuf::from).map_or_else(libraries::find, Ok);
    let mut options = config::build_session_options(&mut early, &matches, libraries.clone().unwrap_or_default());
    if let Some(code) = matches.opt_str("explain") {
        let explanation = explanations::explanation(&code);
        let text = explanation.unwrap_or_else(|| early.early_fatal(format!("{code} is not a valid error code")));
        return explanations::show(&text, options.color);
    }
    if help.is_some() && !options.describe_lints {
        return;
    }
    let program = arguments::program(&early, &matches);
    // Messages name things by their last name alone where that is clear.
    options.trimmed_def_paths = true;
    // Cargo asks to keep the results of a build for the next one, which only matters to those who can use them.
    options.incremental = None;
    let mut sources = Sources::default();
    let is_told = matches.opt_present("jobs") || matches.opt_present("jobs-frontend");
    if !is_told && options.unstable_opts.threads.is_none() {
        options.jobs.frontend = program.as_ref().and_then(|program| threads::for_crate(program, &mut sources));
    }
    drop(early);
    if std::env::var_os("RUST_MIN_STACK").is_none() {
        util::STACK_SIZE.get_or_init(|| STACK);
    }

    let stays = matches.opt_present(arguments::STAY);
    let job = Job { matches, options, program, libraries, stays };
    if stays {
        stay(&job, sources);
    } else {
        build(&job, sources, |built| {
            requests::remark(built.tcx.sess);
            end(built.tcx.sess)
        });
    }
}

/// Ends the process as soon as all files are there. The system takes back what lies in memory at once, while the compiler
/// would go through all of it.
fn end(sess: &Session) {
    // Several threads may hold something that whoever has started this process wants back, and a profile is written last.
    if sess.opts.jobs.frontend.is_some() || sess.prof.enabled() {
        return;
    }
    sess.finish_diagnostics();
    sess.dcx().abort_if_errors();
    sess.dcx().flush_delayed();
    std::process::exit(0);
}

/// Writes to standard output. Whoever reads it may stop before the end, as `head` does, and then there is no more to do.
fn show(text: &str) {
    if std::io::stdout().write_all(text.as_bytes()).is_err() {
        FatalError.raise();
    }
}
