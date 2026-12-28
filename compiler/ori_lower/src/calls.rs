//! The calls of a function, and which functions they lead to.

use rustc_hir::{Expr, ExprKind, HirId};
use rustc_middle::ty::{GenericArgsRef, TyCtxt, TypeckResults};
use rustc_span::def_id::DefId;

use crate::types::named;

/// A call that a function can get to.
#[derive(Clone, Copy, Debug)]
pub struct Call {
    pub id: HirId,
    /// The function that it leads to. For a method of a trait, that is the one that implements it.
    pub function: DefId,
    /// The stretch of the graph that it lies in.
    pub stretch: u32,
}

/// The function that a call names, with its generic arguments. A method of a trait stands for whatever implements it.
pub fn called<'tcx>(
    tcx: TyCtxt<'tcx>,
    types: &TypeckResults<'tcx>,
    call: &Expr<'tcx>,
) -> (DefId, GenericArgsRef<'tcx>) {
    let called = match call.kind {
        ExprKind::MethodCall(..) => {
            let method = types.type_dependent_def_id(call.hir_id);
            method.map(|method| (method, types.node_args(call.hir_id)))
        }
        ExprKind::Call(called, _) => named(tcx, types.expr_ty_adjusted(called)),
        _ => None,
    };
    called.expect("only functions with a name can be called")
}
