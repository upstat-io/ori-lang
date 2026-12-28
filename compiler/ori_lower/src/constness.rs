//! Finds calls in constant functions that lead to functions which are not constant.
//!
//! A constant function can also run while the program is compiled, and only its own kind can run there. That holds for
//! every call that it can get to, whether or not it ever makes it.

use rustc_errors::codes::*;
use rustc_errors::{Applicability, MultiSpan};
use rustc_hir::ExprKind;
use rustc_middle::ty::{AssocContainer, GenericArgsRef, TyCtxt};
use rustc_span::Span;
use rustc_span::def_id::{DefId, LocalDefId};

use crate::calls::{Call, called};

/// Reports those calls of a function that it must not make because it is constant. Returns whether there are any.
pub fn check_constness(tcx: TyCtxt<'_>, def: LocalDefId, calls: &[Call]) -> bool {
    if calls.is_empty() || !tcx.is_const_fn(def.to_def_id()) {
        return false;
    }
    let types = tcx.typeck(def);
    let mut is_wrong = false;
    for call in calls {
        let e = tcx.hir_expect_expr(call.id);
        let span = if let ExprKind::MethodCall(.., span) = e.kind { span } else { e.span };
        let (function, args) = called(tcx, types, e);
        // Which function a trait stands for is not asked here, so all that counts is the trait.
        let of_trait = tcx.trait_of_assoc(function);
        if of_trait.is_none() && tcx.is_const_fn(function) {
            continue;
        }
        is_wrong = true;
        if of_trait.is_some_and(|of| tcx.is_const_trait(of)) {
            tcx.dcx().span_err(span, "ori does not support methods of constant traits in constant functions yet");
        } else {
            not_constant(tcx, span, function, args);
        }
    }
    is_wrong
}

fn not_constant<'tcx>(tcx: TyCtxt<'tcx>, span: Span, function: DefId, args: GenericArgsRef<'tcx>) {
    let what = tcx.def_descr(function);
    let path = tcx.def_path_str_with_args(function, args);
    let message = format!("cannot call non-const {what} `{path}` in constant functions");
    let mut error = tcx.dcx().struct_span_err(span, message);
    error.code(E0015);
    let name = tcx.item_name(function);
    match tcx.opt_associated_item(function) {
        None => {
            error.span_note(tcx.def_span(function), format!("{what} `{name}` is not const"));
        }
        Some(item) if matches!(item.container, AssocContainer::Trait) => {
            let around = item.container_id(tcx);
            let (kind, trait_name) = (tcx.def_descr(around), tcx.item_name(around));
            let mut places = MultiSpan::from_span(tcx.def_span(around));
            places.push_span_label(tcx.def_span(function), format!("this {what} is not const"));
            places.push_span_label(tcx.def_span(around), format!("this {kind} is not const"));
            let why = format!("{what} `{name}` is not const because {kind} `{trait_name}` is not const");
            error.span_note(places, why);
            if !tcx.sess.is_nightly_build() {
                error.help("const traits are not yet supported on stable Rust");
            } else if let Some(around) = around.as_local() {
                if !tcx.features().const_trait_impl() {
                    error.help("add `#![feature(const_trait_impl)]` to the crate attributes to enable const traits");
                }
                let visibility = tcx.hir_expect_item(around).vis_span;
                let visibility = tcx.sess.source_map().span_extend_while_whitespace(visibility);
                error.span_suggestion_verbose(
                    visibility.shrink_to_hi(),
                    format!("consider making trait `{trait_name}` const"),
                    "const ",
                    Applicability::MaybeIncorrect,
                );
            }
        }
        Some(_) => {}
    }
    error.note("calls in constant functions are limited to constant functions, tuple structs and tuple variants");
    error.emit();
}
