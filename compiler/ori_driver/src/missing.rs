//! What the front end takes for granted behind it and this compiler does not have yet.
//!
//! In rustc the parts behind the front end answer some of its questions. Without an answer the front end would stop with
//! an internal error, so each one is refused with the name of what the program uses. They also give some of the lints
//! that a program can expect, and ask for some of the features that it can declare.

use rustc_hir::def::DefKind;
use rustc_hir::{Block, BlockCheckMode, Expr, ExprKind, UnOp};
use rustc_interface::DEFAULT_QUERY_PROVIDERS;
use rustc_middle::lint::LintExpectation;
use rustc_middle::mir::ConstValue;
use rustc_middle::mir::interpret::{ErrorHandled, ReportedErrorInfo, ValTreeCreationError};
use rustc_middle::query::QueryKey;
use rustc_middle::ty::{LitToConstInput, Ty, TyCtxt};
use rustc_middle::util::Providers;
use rustc_session::lint::builtin::*;
use rustc_session::lint::{Lint, LintId, StableLintExpectationId};
use rustc_span::def_id::{DefId, LocalDefId};
use rustc_span::{ErrorGuaranteed, Span};

fn refuse(tcx: TyCtxt<'_>, span: Span, what: &str) -> ! {
    tcx.dcx().span_fatal(span, format!("ori does not support {what} yet"))
}

/// Refuses a coroutine by the name of what the program has in its place, such as an `async` block.
fn refuse_coroutine(tcx: TyCtxt<'_>, coroutine: LocalDefId) -> ! {
    let what = tcx.coroutine_kind(coroutine).map_or("coroutines".into(), |kind| kind.to_plural_string());
    refuse(tcx, tcx.def_span(coroutine), &what)
}

/// Refuses to look into a body for a type that nothing else tells.
fn refuse_hidden_type(tcx: TyCtxt<'_>, body: LocalDefId) -> ErrorGuaranteed {
    let span = tcx.def_span(body);
    match tcx.def_kind(body) {
        // Every function is refused on its own if it defines such a type.
        DefKind::Fn | DefKind::AssocFn => tcx.dcx().span_delayed_bug(span, "this function defines a hidden type"),
        _ => tcx.dcx().span_err(span, "ori does not support types that are only known from how they are used yet"),
    }
}

macro_rules! refuse {
    ($providers:ident: $($what:literal: $($question:ident)+,)+) => {$($(
        $providers.queries.$question = |tcx, key| refuse(tcx, key.default_span(tcx), $what);
    )+)+};
}

pub fn provide(providers: &mut Providers) {
    refuse! { providers:
        "constants that have to be computed": mir_const_qualif mir_for_ctfe promoted_mir valtree_to_const_val,
        "enums": tag_for_variant,
        "this check of a type's values": check_validity_requirement,
    }
    let queries = &mut providers.queries;
    queries.coroutine_by_move_body_def_id = |tcx, coroutine| refuse_coroutine(tcx, coroutine);
    queries.mir_coroutine_witnesses = |tcx, coroutine| refuse_coroutine(tcx, coroutine);
    queries.mir_borrowck = |tcx, body| Err(refuse_hidden_type(tcx, body));
    queries.lint_expectations = lint_expectations;
    queries.trivial_const = literal;
    queries.thir_body = |tcx, constant| Err(refuse_constant(tcx, constant.to_def_id()));
    queries.eval_static_initializer = |tcx, key| Err(without_value(tcx, key.to_def_id()));
    queries.eval_to_allocation_raw = |tcx, key| Err(without_value(tcx, key.value.instance.def_id()));
    queries.eval_to_const_value_raw = |tcx, key| {
        let constant = key.value.instance.def_id();
        tcx.trivial_const(constant).map(|(value, _)| value).ok_or_else(|| without_value(tcx, constant))
    };
    queries.eval_to_valtree =
        |tcx, key| Err(ValTreeCreationError::ErrorHandled(without_value(tcx, key.value.instance.def_id())));
}

/// The value and the type of a constant that is nothing but a literal, perhaps with a minus or in braces. A library keeps
/// those of its own.
fn literal(tcx: TyCtxt<'_>, constant: LocalDefId) -> Option<(ConstValue, Ty<'_>)> {
    let types = tcx.typeck(constant);
    let mut value = tcx.hir_body_owned_by(constant).value;
    // Whatever else is between the braces has to be checked, and that is part of computing the constant.
    while let ExprKind::Block(Block { stmts: [], expr: Some(inner), rules: BlockCheckMode::DefaultBlock, .. }, _) =
        value.kind
    {
        value = inner;
    }
    let (lit, neg) = match value.kind {
        ExprKind::Lit(literal) => (literal.node, false),
        ExprKind::Unary(UnOp::Neg, Expr { kind: ExprKind::Lit(literal), .. }) => (literal.node, true),
        _ => return None,
    };
    let ty = types.tainted_by_errors.is_none().then(|| types.expr_ty(value));
    let known = tcx.lit_to_const(LitToConstInput { lit, ty: Some(ty?), neg })?;
    Some((ConstValue::Scalar(known.try_to_scalar()?), known.ty))
}

/// Refuses to compute a constant. The front end goes on without its value and finds what else there is to say.
fn without_value(tcx: TyCtxt<'_>, constant: DefId) -> ErrorHandled {
    ReportedErrorInfo::non_const_eval_error(refuse_constant(tcx, constant)).into()
}

fn refuse_constant(tcx: TyCtxt<'_>, constant: DefId) -> ErrorGuaranteed {
    // One that is wrong already has no value for anybody.
    let is_wrong = constant.as_local().and_then(|constant| tcx.typeck(constant).tainted_by_errors);
    is_wrong.unwrap_or_else(|| {
        let (place, what) = match tcx.def_kind(constant) {
            DefKind::Const { .. } | DefKind::AssocConst { .. } => (constant, "constants"),
            DefKind::Static { .. } => (constant, "statics"),
            // All values of an enum are asked for, and for one of a library a single message says enough.
            _ if let Some(of_library) = enum_of_library(tcx, constant) => {
                (of_library, "enums with values that have to be computed")
            }
            _ => (constant, "constants that have to be computed"),
        };
        tcx.dcx().span_err(tcx.def_span(place), format!("ori does not support {what} yet"))
    })
}

/// The enum of another crate that has this constant as the value of a variant.
fn enum_of_library(tcx: TyCtxt<'_>, constant: DefId) -> Option<DefId> {
    let variant = tcx.opt_parent(constant).filter(|parent| tcx.def_kind(*parent) == DefKind::Variant)?;
    (!variant.is_local()).then(|| tcx.parent(variant))
}

/// Lints that nobody looks for yet. The last one stands for all that a program can be warned of.
static LINTS: [&&Lint; 9] = [
    &ARITHMETIC_OVERFLOW,
    &CONST_ITEM_MUTATION,
    &FFI_UNWIND_CALLS,
    &FUNCTION_ITEM_REFERENCES,
    &LARGE_ASSIGNMENTS,
    &TAIL_CALL_TRACK_CALLER,
    &TAIL_EXPR_DROP_ORDER,
    &UNCONDITIONAL_PANIC,
    &WARNINGS,
];

/// The lints that nobody looks for yet, without those that no program can name.
pub fn lints() -> impl Iterator<Item = &'static Lint> {
    LINTS.iter().map(|lint| **lint).filter(|lint| lint.name != WARNINGS.name)
}

/// Warns of the features that a program declares and nobody has asked for.
pub fn unused_features(tcx: TyCtxt<'_>) {
    let features = tcx.features();
    // In rustc, steps behind the front end ask for these with every function or parameter, whatever it does.
    let _ = (features.const_precise_live_drops(), features.ergonomic_clones(), features.exhaustive_patterns());
    tcx.report_unused_features();
}

/// The lints that a program expects, without those that nobody looks for. That they have found nothing means nothing.
fn lint_expectations(tcx: TyCtxt<'_>, (): ()) -> Vec<(StableLintExpectationId, LintExpectation)> {
    let mut expectations = (DEFAULT_QUERY_PROVIDERS.queries.lint_expectations)(tcx, ());
    expectations.retain(|(id, _)| {
        let levels = tcx.shallow_lint_levels_on(id.hir_id.owner).specs.get(&id.hir_id.local_id);
        let mut expected = levels.into_iter().flatten().filter(|(_, level)| level.lint_id() == Some(*id));
        !expected.any(|(lint, _)| LINTS.iter().any(|missing| *lint == LintId::of(missing)))
    });
    expectations
}
