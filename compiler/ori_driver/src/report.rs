//! Shows what the checks have found, in the words that rustc uses for the same mistake.

use ori_check::{Finding, Problem};
use ori_graph::{EventKind, NONE};
use ori_lower::{Lowered, Unsupported, symbol};
use rustc_errors::codes::*;
use rustc_errors::{Applicability, Diag, DiagDecorator};
use rustc_hir::def::DefKind;
use rustc_middle::ty::{Instance, TyCtxt};
use rustc_session::lint::builtin::UNCONDITIONAL_RECURSION;
use rustc_span::def_id::{DefId, LOCAL_CRATE, LocalDefId};
use rustc_span::{Span, sym};

pub use self::needless::report as needless;
use self::unset::Unset;

mod needless;
mod unset;

pub fn unsupported(tcx: TyCtxt<'_>, found: Unsupported) {
    let mut error = tcx.dcx().struct_span_err(found.span, format!("ori does not support {} yet", found.what));
    if let Some(label) = found.label {
        error.span_label(found.span, label);
    }
    if let Some(help) = found.help {
        error.help(help);
    }
    error.emit();
}

/// A program that starts with Rust's own `fn main`. What calls that function is part of `std`.
pub fn rust_main(tcx: TyCtxt<'_>, main: DefId) {
    if tcx.lang_items().start_fn().is_none() {
        let mut error = tcx.dcx().struct_err("using `fn main` requires the standard library");
        error.help("use `#![no_main]` to bypass the Rust generated entrypoint and declare a platform specific entrypoint yourself, usually with `#[no_mangle]`");
        error.emit();
        return;
    }
    let what = "programs that start with `std`, which calls Rust's `fn main`,".to_string();
    let help = "use `#![no_std]`, `#![no_main]` and `#[unsafe(no_mangle)] extern \"C\" fn main() -> i32`";
    unsupported(tcx, Unsupported { span: tcx.def_span(main), what, label: None, help: Some(help) });
}

/// Other crates than `core`. They bring code along, and libraries that have to be linked.
pub fn other_crates(tcx: TyCtxt<'_>) {
    for number in tcx.crates(()) {
        let name = tcx.crate_name(*number);
        // Those that another crate needs come with that one.
        let named = tcx.extern_crate(*number).filter(|named| named.dependency_of == LOCAL_CRATE);
        let Some(named) = named.filter(|_| ![sym::core, sym::compiler_builtins].contains(&name)) else { continue };
        let help = (name == sym::std).then_some("use `#![no_std]` to do without it");
        let what = format!("the crate `{name}`");
        unsupported(tcx, Unsupported { span: named.span, what, label: None, help });
    }
}

/// Two functions that the linker could not tell apart.
pub fn same_symbol(tcx: TyCtxt<'_>, name: &str) -> ! {
    let is_function = |body: &LocalDefId| matches!(tcx.def_kind(*body), DefKind::Fn | DefKind::AssocFn);
    let has_it = |body: &LocalDefId| symbol(tcx, Instance::mono(tcx, body.to_def_id())) == name;
    let functions = tcx.hir_body_owners().filter(is_function).filter(has_it);
    let mut places: Vec<Span> = functions.map(|body| tcx.def_span(body)).collect();
    places.sort_by_key(|place| place.lo());
    tcx.dcx().span_fatal(places[1], format!("symbol `{name}` is already defined"))
}

/// A function that cannot end before one of these calls of itself has ended.
pub fn endless(tcx: TyCtxt<'_>, body: LocalDefId, calls: &[Span]) {
    let declared = tcx.def_span(body);
    let warning = DiagDecorator(|warning: &mut Diag<'_, ()>| {
        warning.primary_message("function cannot return without recursing");
        warning.span_label(declared, "cannot return without recursing");
        for call in calls {
            warning.span_label(*call, "recursive call site");
        }
        warning.help("a `loop` may express intention better if this is on purpose");
    });
    tcx.emit_node_span_lint(UNCONDITIONAL_RECURSION, tcx.local_def_id_to_hir_id(body), declared, warning);
}

pub fn finding(tcx: TyCtxt<'_>, body: LocalDefId, lowered: &Lowered<'_>, finding: &Finding) {
    let graph = lowered.graph;
    let place = |span: ori_graph::Span| lowered.place(span);
    let local = finding.local as usize;
    let name = graph.text_of(graph.local_name[local]);
    let (used, declared) = (place(finding.span), place(graph.local_span[local]));
    match finding.problem {
        Problem::Unset => {
            let is_assignment = |kind| matches!(kind, EventKind::Assign | EventKind::Update);
            let assignments = graph.events().filter(|event| event.local == finding.local && is_assignment(event.kind));
            let assigned = assignments.map(|event| place(event.span)).collect();
            let earlier = finding.earlier.iter().map(|span| place(*span)).collect();
            Unset { tcx, body, name, used, declared, assigned, earlier }.report();
        }
        Problem::SetAgain if graph.local_parameter[local] != NONE => {
            set_again(tcx, "to immutable argument", name, used, declared, None);
        }
        Problem::SetAgain => {
            let first = finding.earlier.first().map(|span| place(*span)).filter(|first| *first != used);
            set_again(tcx, "twice to immutable variable", name, used, declared, first);
        }
    }
}

fn set_again(tcx: TyCtxt<'_>, what: &str, name: &str, used: Span, declared: Span, first: Option<Span>) {
    let mut error = tcx.dcx().struct_span_err(used, format!("cannot assign {what} `{name}`"));
    error.code(E0384);
    if let Some(first) = first {
        error.span_label(first, format!("first assignment to `{name}`"));
    }
    error.span_suggestion_verbose(
        declared.shrink_to_lo(),
        "consider making this binding mutable",
        "mut ",
        Applicability::MachineApplicable,
    );
    error.span_label(used, format!("cannot assign {what}"));
    error.emit();
}
