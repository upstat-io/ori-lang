//! Whether anything can ever meet the bounds that a program writes down.
//!
//! The type checker believes the bounds of a function inside of it, even those that contradict what is there. What they
//! ask about lifetimes it leaves to whoever checks borrows, for each call anew. A function that is generic over nothing
//! but lifetimes needs only one answer for all of its callers.

use rustc_infer::infer::TyCtxtInferExt;
use rustc_middle::ty::{Clause, ClauseKind, GenericArgs, GenericParamDefKind};
use rustc_middle::ty::{Ty, TyCtxt, TypingEnv, Unnormalized, Upcast};
use rustc_span::def_id::{CRATE_DEF_ID, DefId};
use rustc_trait_selection::traits::{Obligation, ObligationCause, ObligationCtxt};

/// Whether there are lifetimes for which everything holds that a function asks of its callers.
pub fn can_be_called(tcx: TyCtxt<'_>, function: DefId) -> bool {
    // What implements a method of a trait is called through the trait, and that may ask for more. If it does not match
    // that method, then the front end has said so, and nobody can call it like this.
    let matches = |function| tcx.compare_impl_item(function).is_ok();
    let method = tcx.trait_item_of(function).filter(|_| function.as_local().is_none_or(matches));
    // Whether the trait itself holds has been checked where it is implemented.
    let asks_as_a_method = method.is_some_and(|method| !tcx.clauses_of(method).clauses.is_empty());
    if !asks_as_a_method && tcx.param_env(function).caller_bounds().is_empty() {
        return true;
    }
    // If a bound holds for any lifetime of a call, then it holds for the longest.
    let mut args = GenericArgs::for_item(tcx, function, |parameter, _| match parameter.kind {
        GenericParamDefKind::Lifetime => tcx.lifetimes.re_static.into(),
        _ => tcx.mk_param_from_def(parameter),
    });
    if method.is_some() {
        let implementation = tcx.parent(function);
        let of = tcx.impl_trait_ref(implementation).instantiate(tcx, args).skip_norm_wip();
        args = args.rebase_onto(tcx, implementation, of.args);
    }
    hold(tcx, tcx.clauses_of(method.unwrap_or(function)).instantiate(tcx, args).clauses)
}

/// Whether everything holds that the definitions ask for which a type names. It has no lifetimes itself.
pub fn is_well_formed<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> bool {
    hold(tcx, vec![Unnormalized::new_wip(ClauseKind::WellFormed(ty.into()).upcast(tcx))])
}

fn hold<'tcx>(tcx: TyCtxt<'tcx>, clauses: Vec<Unnormalized<'tcx, Clause<'tcx>>>) -> bool {
    // With the older solver of the front end, a bound that leads to ever more bounds ends the compiler.
    let solver = tcx.infer_ctxt().with_next_trait_solver(true).enable_next_solver_overflow_fcw(false);
    let (solver, nothing_promised) = solver.build_with_typing_env(TypingEnv::fully_monomorphized());
    let goals = ObligationCtxt::new(&solver);
    let cause = ObligationCause::dummy();
    for clause in clauses {
        let clause = goals.normalize(&cause, nothing_promised, clause);
        goals.register_obligation(Obligation::new(tcx, cause.clone(), nothing_promised, clause));
    }
    goals.evaluate_obligations_error_on_ambiguity().no_errors()
        && goals.resolve_regions(CRATE_DEF_ID, nothing_promised, []).is_empty()
}
