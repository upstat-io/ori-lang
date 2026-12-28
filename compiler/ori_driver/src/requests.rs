//! What the command line can ask for that this compiler cannot do yet.
//!
//! Every option that ori knows stands in a table here. Any other one that rustc has is refused by its name, and so are
//! the values of known ones that would be missing from the result.

use ori_passes::Sequence;
use rustc_middle::ty::TyCtxt;
use rustc_session::Session;
use rustc_session::config::{CrateType, DebugInfo, InstrumentCoverage, OutputType};
use rustc_session::getopts::Matches;
use rustc_span::{Span, sym};
use rustc_target::spec::{CodeModel, FramePointer, LinkerFeatures};

use crate::arguments;
use crate::compile::passes;

/// What ori does with an option.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Treatment {
    /// What it asks for happens, or is so in any case.
    Followed,
    /// It decides what a program checks when it runs. It would also change how fast the program is.
    Partly,
    /// It would only change how fast or how large something is, or what a debugger sees.
    WithoutEffect,
    /// It may only be given with the value that it has anyway.
    OnlyDefault,
    Refused,
}

use Treatment::{Followed, OnlyDefault, Partly, Refused, WithoutEffect};

/// The names of the options, by the letter that they follow. It is empty for those that stand on their own.
const OPTIONS: [(&str, Treatment, &str); 7] = [
    (
        "",
        Followed,
        "
        C L O Z allow cap-lints cfg check-cfg codegen color crate-name crate-type deny diagnostic-width edition emit
        env-set error-format explain extern forbid force-warn g help jobs jobs-backend jobs-frontend jobs-linker json l
        o out-dir print remap-path-prefix remap-path-scope stay sysroot target test verbose version warn
        ",
    ),
    (
        "C",
        Followed,
        "
        debug-assertions default-linker-libraries extra-filename help jump-tables link-arg link-args link-dead-code
        linker metadata no-prepopulate-passes no-redzone no-vectorize-loops no-vectorize-slp overflow-checks panic
        passes relocation-model relro-level save-temps strip symbol-mangling-version target-feature
        unsafe-allow-abi-mismatch
        ",
    ),
    ("C", Partly, "opt-level"),
    ("C", OnlyDefault, "target-cpu"),
    (
        "C",
        WithoutEffect,
        "
        codegen-units collapse-macro-debuginfo control-flow-guard debuginfo dlltool dwarf-version embed-bitcode
        incremental lto profile-use split-debuginfo
        ",
    ),
    (
        "Z",
        Followed,
        "
        allow-features assume-incomplete-release assumptions-on-binders binary-dep-depinfo check-cfg-all-expected
        checksum-hash-algorithm codegen-source-order crate-attr deduplicate-diagnostics dep-info-omit-d-target
        disable-fast-paths disable-param-env-normalization-hack eagerly-emit-delayed-bugs experimental-default-bounds
        flatten-format-args fmt-debug force-unstable-if-unmarked future-incompat-test has-thread-local help
        higher-ranked-assumptions hint-msrv identify-regions ignore-directory-in-diagnostics-source-blocks
        implicit-sysroot-deps input-stats internal-testing-features layout-seed link-directives macro-backtrace
        macro-stats min-recursion-limit namespaced-crates next-solver no-codegen no-implied-bounds-compat no-leak-check
        parse-crate-root-only pre-link-arg pre-link-args proc-macro-backtrace proc-macro-execution-strategy
        randomize-layout remap-cwd-prefix renormalize-rigid-aliases self-profile self-profile-counter
        self-profile-events shell-argfiles simulate-remapped-rust-src-base span-debug span-free-formats
        src-hash-algorithm teach terminal-urls threads time-passes time-passes-format trace-macros track-diagnostics
        translate-remapped-path-to-local-path
        treat-err-as-bug trim-diagnostic-paths ub-checks ui-testing unstable-options verbose-internals
        write-long-types-to-disk
        ",
    ),
    (
        "Z",
        WithoutEffect,
        "
        annotate-moves box-noalias cache-proc-macros cross-crate-inline-threshold debug-info-type-line-numbers
        debuginfo-compression debuginfo-for-profiling disable-incr-comp-backend-caching dwarf-version dylib-lto
        embed-source fewer-names hint-mostly-unused inline-llvm inline-mir inline-mir-forwarder-threshold
        inline-mir-hint-threshold inline-mir-preserve-debug inline-mir-threshold llvm-writable merge-functions
        mir-opt-level mir-strip-debuginfo no-generate-arange-section no-parallel-backend plt profile-sample-use
        relax-elf-relocations share-generics split-dwarf-inlining split-dwarf-kind split-dwarf-out-dir thinlto tune-cpu
        ",
    ),
];

type Asked = fn(&Session) -> bool;

/// The options behind `-C` that may only have their usual value, each with whether it has another one.
const ONLY_DEFAULT: &[(&str, Asked)] = &[
    ("code-model", |sess| sess.code_model().is_some_and(|model| model != CodeModel::Small)),
    ("force-frame-pointers", |sess| sess.opts.cg.force_frame_pointers != FramePointer::MayOmit),
    ("force-unwind-tables", |sess| sess.opts.cg.force_unwind_tables == Some(true)),
    ("instrument-coverage", |sess| sess.opts.cg.instrument_coverage != InstrumentCoverage::No),
    ("link-self-contained", |sess| sess.opts.cg.link_self_contained.is_linker_enabled()),
    ("linker-features", |sess| sess.opts.cg.linker_features.enabled.contains(LinkerFeatures::LLD)),
    ("linker-plugin-lto", |sess| sess.opts.cg.linker_plugin_lto.enabled()),
    ("prefer-dynamic", |sess| sess.opts.cg.prefer_dynamic),
    ("profile-generate", |sess| sess.opts.cg.profile_generate.enabled()),
    ("rpath", |sess| sess.opts.cg.rpath),
];

/// What makes the processor another one than ori knows, each with its name in the message that refuses it. A program can
/// ask in its configuration what the processor is able to do.
const PROCESSOR: &[(Asked, &str)] = &[
    (|sess| sess.opts.target_triple.tuple() != TARGET, "targets other than `x86_64-unknown-linux-gnu`"),
    (
        |sess| sess.opts.cg.target_cpu.as_ref().is_some_and(|cpu| *cpu != sess.target.cpu),
        "`-C target-cpu` other than `x86-64`",
    ),
];

/// What the options that ori follows can still ask for in vain, each with its name in the message that refuses it.
const MISSING: &[(Asked, &str)] = &[
    (|sess| sess.opts.test, "`--test`"),
    (|sess| emits(sess, OutputType::Assembly), "`--emit=asm`"),
    (|sess| emits(sess, OutputType::Metadata), "`--emit=metadata`"),
    (|sess| emits(sess, OutputType::Mir), "`--emit=mir`"),
    (|sess| emits(sess, OutputType::LlvmAssembly), "`--emit=llvm-ir`"),
    (|sess| emits(sess, OutputType::Bitcode), "`--emit=llvm-bc`"),
    (|sess| emits(sess, OutputType::ThinLinkBitcode), "`--emit=thin-link-bitcode`"),
    (|sess| sess.crt_static(Some(CrateType::Executable)), "programs without shared libraries (`+crt-static`)"),
];

const TARGET: &str = "x86_64-unknown-linux-gnu";

fn emits(sess: &Session, kind: OutputType) -> bool {
    sess.opts.output_types.contains_key(&kind)
}

/// What ori does with an option, whose name is written with `-`.
pub fn treatment(letter: &str, name: &str) -> Treatment {
    if letter == "C" && ONLY_DEFAULT.iter().any(|(option, _)| *option == name) {
        return OnlyDefault;
    }
    let mut options = OPTIONS.iter().filter(|(of, ..)| *of == letter);
    let known = options.find(|(_, _, names)| names.split_whitespace().any(|known| known == name));
    known.map_or(Refused, |(_, treatment, _)| *treatment)
}

/// The name of an option that was given with a value or without one.
fn name(given: &str) -> String {
    given.split('=').next().unwrap_or_default().replace('_', "-")
}

/// The names of what a table lists and the command line asks for.
fn asked_for(sess: &Session, table: &[(Asked, &str)]) -> impl Iterator<Item = String> {
    table.iter().filter(|(is_asked_for, _)| is_asked_for(sess)).map(|(_, what)| what.to_string())
}

/// Ends the session if something is missing. Whatever is given twice is refused once.
fn refuse(sess: &Session, missing: &[String]) {
    for (at, what) in missing.iter().enumerate() {
        if !missing[..at].contains(what) {
            sess.dcx().err(format!("ori does not support {what} yet"));
        }
    }
    sess.dcx().abort_if_errors();
}

/// Ends the session if it is about a processor whose abilities are not known here.
pub fn check_processor(sess: &Session) {
    refuse(sess, &asked_for(sess, PROCESSOR).collect::<Vec<_>>());
}

/// Ends the session if something was asked for that would be missing from the result.
pub fn check(sess: &Session, matches: &Matches) {
    let mut missing: Vec<String> = asked_for(sess, PROCESSOR).collect();
    for option in arguments::known().iter().filter(|option| matches.opt_present(option.name)) {
        if treatment("", option.name) == Refused {
            missing.push(format!("`--{}`", option.name));
        }
    }
    for letter in ["C", "Z"] {
        let given = matches.opt_strs(letter);
        let names = given.iter().map(|given| name(given)).filter(|name| treatment(letter, name) == Refused);
        missing.extend(names.map(|name| format!("`-{letter} {name}`")));
    }
    for (option, _) in ONLY_DEFAULT.iter().filter(|(_, has_another)| has_another(sess)) {
        // The last one counts, as for all options.
        let given = matches.opt_strs("C").into_iter().rfind(|given| name(given) == *option);
        missing.push(format!("`-C {}`", given.as_deref().unwrap_or(option)));
    }
    missing.extend(asked_for(sess, MISSING));
    // These are the passes of this compiler, and rustc's are others.
    if let Err(unknown) = Sequence::new(&passes(sess)) {
        let refusal = sess.dcx().struct_err(format!("ori does not support `-C passes={}` yet", unknown.0));
        refusal.with_note(unknown.to_string()).emit();
    }
    refuse(sess, &missing);
}

/// Says what was asked for and is missing from the result, now that there is one. Cargo asks for debug information in
/// every debug build, so that is no reason to stop.
pub fn remark(sess: &Session) {
    if sess.opts.debuginfo != DebugInfo::None {
        sess.dcx().warn("ori does not support debug information yet, so debuggers will not find the source");
    }
}

/// Ends the session if the crate is something else than a program. The command line can say so, or else an attribute of
/// the crate, whose place is given. What a constant function may use when it is part of the standard library is not
/// checked, so nothing can claim to be that.
pub fn check_crate(tcx: TyCtxt<'_>, attribute: Option<Span>) {
    let mut features = tcx.features().enabled_features_iter_stable_order();
    if let Some((feature, place)) = features.find(|(name, _)| *name == sym::staged_api) {
        tcx.dcx().span_err(place, format!("ori does not support the feature `{feature}` yet"));
    }
    if tcx.crate_types().iter().any(|kind| *kind != CrateType::Executable) {
        let mut refusal = tcx.dcx().struct_fatal("ori does not support crates that are not programs yet");
        if let Some(place) = attribute.filter(|_| tcx.sess.opts.crate_types.is_empty()) {
            refusal.span(place);
        }
        refusal.emit();
    }
}
