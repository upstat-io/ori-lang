//! Builds a crate, from its text to the files that were asked for.

use ori_link::{Functions, Program};
use rustc_errors::timings::TimingSection;
use rustc_interface::replace::{self, Names};
use rustc_interface::{create_and_enter_global_ctxt, passes};
use rustc_middle::query::QueryCache;
use rustc_middle::ty::TyCtxt;
use rustc_session::config::OutputType;
use rustc_span::def_id::LOCAL_CRATE;
use rustc_span::sym;

use crate::compile::{self, Made, Wanted};
use crate::job::Job;
use crate::sources::Sources;
use crate::{libraries, missing, output, questions, requests, show};

/// A crate that has been built, while everything that is known about it is still there.
pub struct Built<'ra, 'tcx> {
    pub tcx: TyCtxt<'tcx>,
    /// Its names, if the compiler stays.
    pub names: Option<Names<'ra, 'tcx>>,
    /// All of its functions as machine code, also those that nobody calls.
    pub functions: Functions,
    /// The program that these functions are in, if there is one and no other linker has made it.
    pub program: Option<Program>,
}

/// Builds a crate and then hands it on. Gives nothing back if something was asked that needs no build.
pub fn build<R: Send>(job: &Job, sources: Sources, then: impl FnOnce(Built) -> R + Send) -> Option<R> {
    rustc_interface::run_compiler(job.config(sources), |compiler| {
        let sess = &compiler.sess;
        if sess.opts.describe_lints {
            show(&questions::lints(sess));
            return None;
        }
        if !sess.opts.prints.is_empty() {
            questions::answer(sess);
            return None;
        }
        if job.program.is_none() {
            sess.dcx().fatal("no input filename given");
        }
        requests::check(sess, &job.matches);
        if let Err(places) = &job.libraries {
            libraries::missing(sess, places);
        }
        let krate = passes::parse(sess);
        if sess.opts.unstable_opts.parse_crate_root_only {
            return None;
        }
        let kind_of_crate = krate.attrs.iter().find(|attribute| attribute.has_name(sym::crate_type));
        let kind_of_crate = kind_of_crate.map(|attribute| attribute.span);
        let (result, _) = create_and_enter_global_ctxt(compiler, krate, |tcx| {
            requests::check_crate(tcx, kind_of_crate);
            let arenas = replace::arenas();
            let mut names = None;
            let made = tcx.dcx().in_order(|| {
                match job.stays {
                    true => names = Some(Names::of(tcx, &arenas)),
                    false => _ = tcx.resolver_for_lowering(),
                }
                check(tcx, job.stays)
            })?;
            let Made { functions, graphs } = Made::together(tcx, made);
            if output::needs_graphs(sess) {
                output::write_graphs(tcx, &graphs);
            }
            let program = output::write(tcx, &functions, None, job.stays);
            check_names(tcx);
            Some(then(Built { tcx, names, functions, program }))
        });
        result
    })
}

/// Checks a crate whose names are known, and makes of its functions what is needed for the files that were asked for.
/// Gives nothing back if nobody wants more than a list of its files.
fn check(tcx: TyCtxt<'_>, stays: bool) -> Option<Vec<Made>> {
    passes::write_dep_info(tcx);
    if tcx.sess.opts.output_types.keys().all(|kind| *kind == OutputType::DepInfo) {
        return None;
    }
    passes::run_required_analyses(tcx);
    if !stays {
        // From here on it takes no lock to look up a definition, since no more of them can come.
        tcx.untracked().definitions.freeze();
    }
    let made = compile_functions(tcx);
    // The lints, which rustc only runs over a crate without mistakes.
    tcx.ensure_ok().analysis(());
    tcx.dcx().abort_if_errors();
    // Whether the libraries that the crate names make sense together.
    tcx.ensure_ok().native_libraries(LOCAL_CRATE);
    missing::unused_features(tcx);
    tcx.dcx().abort_if_errors();
    Some(made)
}

fn compile_functions(tcx: TyCtxt<'_>) -> Vec<Made> {
    let sess = tcx.sess;
    let wanted = match (output::needs_code(sess), output::needs_graphs(sess)) {
        (_, true) => Wanted::CodeAndGraphs,
        (true, false) => Wanted::Code,
        (false, false) => Wanted::Nothing,
    };
    let _timing = output::needs_code(sess).then(|| sess.timings.section_guard(sess.dcx(), TimingSection::Codegen));
    sess.time("compile_functions", || compile::functions(tcx, wanted))
}

/// By which path others can use something takes a walk through all libraries, and only messages are worth it.
pub fn check_names(tcx: TyCtxt<'_>) {
    let has_walked = || tcx.query_system.query_vtables.visible_parent_map.cache.lookup(&()).is_some();
    debug_assert!(tcx.dcx().has_printed() || !has_walked(), "something was named as in a message");
}
