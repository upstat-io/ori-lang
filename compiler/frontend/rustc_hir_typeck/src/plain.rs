//! A short way for operators on plain values: numbers, `bool` and `char`.
//!
//! Every operator is checked as if it were overloaded: the right side gets a type variable, the
//! trait's method is looked up for it, and all that the trait demands has to be proven. When both
//! sides are plain, writeback takes all of that back. Most operators in most programs are like
//! that. So here the answer comes from the language's own rules, if both sides are plain and fit
//! each other. A look at the right side tells that before it is checked. Any other operator goes
//! the long way, also if the look was wrong, since a variable has got its type in the meantime.
//! What is inferred, what is reported and in which order is the same either way.

use rustc_ast::{LitFloatType, LitIntType, LitKind};
use rustc_hir::def::{DefKind, Res};
use rustc_hir::def_id::DefId;
use rustc_hir::{Expr, ExprKind, PrimTy, QPath, TyKind, UnOp};
use rustc_middle::ty::fast_reject::{TreatParams, simplify_type};
use rustc_middle::ty::{self, Ty};

use crate::op::{BinOpCategory, Op, lang_item_for_binop, lang_item_for_unop};
use crate::{Expectation, FnCtxt};

/// How many operators inside each other to look through at once. Each of them looks again at what
/// lies inside of it.
const DEPTH: u32 = 6;

/// The type of a plain value.
#[derive(Clone, Copy)]
pub(crate) enum Plain<'tcx> {
    Known(Ty<'tcx>),
    /// Some integer. Which one is still open.
    Integer,
    /// Some floating point number.
    Float,
}

impl<'tcx> Plain<'tcx> {
    fn new(ty: Ty<'tcx>) -> Option<Self> {
        match ty.kind() {
            ty::Int(_) | ty::Uint(_) | ty::Float(_) | ty::Bool | ty::Char => Some(Plain::Known(ty)),
            ty::Infer(ty::IntVar(_)) => Some(Plain::Integer),
            ty::Infer(ty::FloatVar(_)) => Some(Plain::Float),
            _ => None,
        }
    }

    fn is_integer(self) -> bool {
        match self {
            Plain::Known(ty) => ty.is_integral(),
            Plain::Integer => true,
            Plain::Float => false,
        }
    }

    fn is_float(self) -> bool {
        match self {
            Plain::Known(ty) => ty.is_floating_point(),
            Plain::Integer => false,
            Plain::Float => true,
        }
    }

    fn is_bool(self) -> bool {
        matches!(self, Plain::Known(ty) if ty.is_bool())
    }

    /// What two operands of the same type have in common. None if they cannot have the same type.
    fn and(self, other: Self) -> Option<Self> {
        match (self, other) {
            (Plain::Known(one), Plain::Known(other)) => (one == other).then_some(self),
            (Plain::Known(_), Plain::Integer) => self.is_integer().then_some(self),
            (Plain::Known(_), Plain::Float) => self.is_float().then_some(self),
            (_, Plain::Known(_)) => other.and(self),
            (Plain::Integer, Plain::Integer) | (Plain::Float, Plain::Float) => Some(self),
            (Plain::Integer, Plain::Float) | (Plain::Float, Plain::Integer) => None,
        }
    }

    /// What an operator gives, if the language itself knows it for these operands. A comparison
    /// gives a `bool`.
    fn operator(category: BinOpCategory, left: Self, right: Self) -> Option<Self> {
        match category {
            BinOpCategory::Shortcircuit => None,
            BinOpCategory::Shift => (left.is_integer() && right.is_integer()).then_some(left),
            BinOpCategory::Math => {
                left.and(right).filter(|both| both.is_integer() || both.is_float())
            }
            BinOpCategory::Bitwise => {
                left.and(right).filter(|both| both.is_integer() || both.is_bool())
            }
            BinOpCategory::Comparison => left.and(right),
        }
    }
}

impl<'a, 'tcx> FnCtxt<'a, 'tcx> {
    /// Checks the right side of an operator whose left side is checked already, and gives the types
    /// of the right side and of the whole. An operator that has to go the long way is an error, with
    /// the type of the right side if that has been checked by then.
    pub(crate) fn check_plain_binop(
        &self,
        op: Op,
        lhs_expr: &'tcx Expr<'tcx>,
        lhs_ty: Ty<'tcx>,
        rhs_expr: &'tcx Expr<'tcx>,
    ) -> Result<(Ty<'tcx>, Ty<'tcx>), Option<Ty<'tcx>>> {
        let category = op.category();
        let fits = |right: Option<Plain<'tcx>>| {
            let left = Plain::new(self.shallow_resolve(lhs_ty));
            left.zip(right).and_then(|(left, right)| Plain::operator(category, left, right))
        };
        fits(self.look_ahead(rhs_expr, DEPTH)).ok_or(None)?;
        let (_, trait_did) = lang_item_for_binop(self.tcx, op);
        let expected = trait_did.and_then(|trait_did| self.expected_operand(trait_did, lhs_ty));
        let expected = expected.ok_or(None)?;
        // What else is open gets its turn as often as on the long way.
        self.select_obligations_where_possible(|_| {});
        let rhs_ty = self.check_expr_with_expectation(rhs_expr, expected);
        let rhs_ty = self.resolve_vars_with_obligations(rhs_ty);
        fits(Plain::new(rhs_ty)).ok_or(Some(rhs_ty))?;
        let return_ty = self.enforce_builtin_binop_types(
            lhs_expr.span,
            lhs_ty,
            rhs_expr.span,
            rhs_ty,
            category,
        );
        Ok((rhs_ty, return_ty))
    }

    /// Whether an operator with a single operand of this type needs no trait. It gives the same
    /// type then.
    pub(crate) fn is_plain_unop(&self, op: UnOp, operand_ty: Ty<'tcx>) -> bool {
        let is_known = match op {
            UnOp::Not => operand_ty.is_integral() || operand_ty.is_bool(),
            // An integer whose type is open may still turn out to have no sign.
            UnOp::Neg => operand_ty.is_floating_point() || matches!(operand_ty.kind(), ty::Int(_)),
            UnOp::Deref => false,
        };
        let (_, trait_did) = lang_item_for_unop(self.tcx, op);
        is_known && trait_did.is_some_and(|trait_did| !self.is_bound(trait_did))
    }

    /// Whether this type has no supertype but itself.
    pub(crate) fn is_plain(&self, ty: Ty<'tcx>) -> bool {
        Plain::new(self.shallow_resolve(ty)).is_some()
    }

    /// Whether something is said about a trait in the bounds of the function. Inference prefers
    /// that to implementations.
    fn is_bound(&self, trait_did: DefId) -> bool {
        self.param_env.caller_bounds().iter().any(|clause| {
            clause.as_trait_clause().is_some_and(|clause| clause.def_id() == trait_did)
        })
    }

    /// What the trait alone says about the right side of an operator with a plain left side. None
    /// if that takes more than counting implementations.
    fn expected_operand(&self, trait_did: DefId, lhs_ty: Ty<'tcx>) -> Option<Expectation<'tcx>> {
        if self.is_bound(trait_did) {
            return None;
        }
        // An open type leaves the choice between all numbers.
        let Plain::Known(_) = Plain::new(lhs_ty)? else { return Some(Expectation::NoExpectation) };
        let impls = self.tcx.trait_impls_of(trait_did);
        let is_from_same_crate = |id: &DefId| id.krate == trait_did.krate;
        // Those for any type at all are only for function pointers, if they come with the trait.
        if !impls.blanket_impls().iter().all(is_from_same_crate) {
            return None;
        }
        let lhs = simplify_type(self.tcx, lhs_ty, TreatParams::InstantiateWithInfer)?;
        match impls.non_blanket_impls().get(&lhs)?.as_slice() {
            // The only one there is decides.
            [only] => {
                let rhs_ty = self.tcx.impl_trait_ref(*only).skip_binder().args.type_at(1);
                (rhs_ty == lhs_ty).then_some(Expectation::ExpectHasType(lhs_ty))
            }
            // Those that come with the trait have no conditions, so two of them leave it open.
            several => {
                let count = several.iter().filter(|id| is_from_same_crate(id)).count();
                (count > 1).then_some(Expectation::NoExpectation)
            }
        }
    }

    /// The type that an expression will have, if it is a plain one as far as can be seen before the
    /// expression is checked.
    fn look_ahead(&self, expr: &Expr<'tcx>, depth: u32) -> Option<Plain<'tcx>> {
        let tcx = self.tcx;
        let ty = match expr.kind {
            ExprKind::Lit(lit) => match lit.node {
                LitKind::Int(_, LitIntType::Signed(ty)) => Ty::new_int(tcx, ty),
                LitKind::Int(_, LitIntType::Unsigned(ty)) => Ty::new_uint(tcx, ty),
                LitKind::Int(_, LitIntType::Unsuffixed) => return Some(Plain::Integer),
                LitKind::Float(_, LitFloatType::Suffixed(ty)) => Ty::new_float(tcx, ty),
                LitKind::Float(_, LitFloatType::Unsuffixed) => return Some(Plain::Float),
                LitKind::Byte(_) => tcx.types.u8,
                LitKind::Bool(_) => tcx.types.bool,
                LitKind::Char(_) => tcx.types.char,
                _ => return None,
            },
            ExprKind::Path(QPath::Resolved(None, path)) => match path.res {
                Res::Local(id) => self.shallow_resolve(*self.locals.borrow().get(&id)?),
                Res::Def(DefKind::Const { .. } | DefKind::Static { .. }, id) => {
                    tcx.type_of(id).skip_binder()
                }
                _ => return None,
            },
            ExprKind::Call(function, _) => match function.kind {
                ExprKind::Path(QPath::Resolved(None, path)) => match path.res {
                    Res::Def(DefKind::Fn, id) => {
                        tcx.fn_sig(id).skip_binder().output().skip_binder()
                    }
                    _ => return None,
                },
                _ => return None,
            },
            ExprKind::Cast(_, ty) => match ty.kind {
                TyKind::Path(QPath::Resolved(None, path)) => match path.res {
                    Res::PrimTy(PrimTy::Int(ty)) => Ty::new_int(tcx, ty),
                    Res::PrimTy(PrimTy::Uint(ty)) => Ty::new_uint(tcx, ty),
                    Res::PrimTy(PrimTy::Float(ty)) => Ty::new_float(tcx, ty),
                    Res::PrimTy(PrimTy::Bool) => tcx.types.bool,
                    Res::PrimTy(PrimTy::Char) => tcx.types.char,
                    _ => return None,
                },
                _ => return None,
            },
            ExprKind::DropTemps(inner) => return self.look_ahead(inner, depth),
            ExprKind::Unary(UnOp::Neg | UnOp::Not, _) if depth == 0 => {
                return self.look_further(expr);
            }
            ExprKind::Unary(op @ (UnOp::Neg | UnOp::Not), inner) => {
                let inner = self.look_ahead(inner, depth - 1)?;
                let is_known = match op {
                    UnOp::Neg => inner.is_integer() || inner.is_float(),
                    _ => inner.is_integer() || inner.is_bool(),
                };
                return is_known.then_some(inner);
            }
            ExprKind::Binary(op, left, right) => match BinOpCategory::from(op.node) {
                BinOpCategory::Shortcircuit | BinOpCategory::Comparison => tcx.types.bool,
                _ if depth == 0 => return self.look_further(expr),
                category => {
                    let left = self.look_ahead(left, depth - 1)?;
                    let right = self.look_ahead(right, depth - 1)?;
                    return Plain::operator(category, left, right);
                }
            },
            _ => return None,
        };
        Plain::new(ty)
    }

    /// The same for an operator that lies deep inside of others. All of those around it ask, so the
    /// answer is kept.
    fn look_further(&self, expr: &Expr<'tcx>) -> Option<Plain<'tcx>> {
        let id = expr.hir_id.local_id;
        let seen = self.seen_ahead.borrow().get(&id).copied();
        seen.unwrap_or_else(|| {
            let plain = self.look_ahead(expr, DEPTH);
            self.seen_ahead.borrow_mut().insert(id, plain);
            plain
        })
    }
}
