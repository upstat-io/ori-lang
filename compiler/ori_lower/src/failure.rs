//! Which operations on numbers can fail while the program runs.

use ori_graph::Number;
use rustc_ast::LitKind;
use rustc_hir::{BinOpKind, Expr, ExprKind, Lit, UnOp};
use rustc_middle::ty::{TyCtxt, TypeckResults};

use crate::types::number;

/// How an operation can fail.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Failure {
    /// The result does not fit its type.
    Overflow,
    /// The divisor is zero, or the quotient does not fit its type.
    Division,
    /// The number of places to shift by is not smaller than the number of bits.
    Shift,
}

impl Failure {
    /// Said about the place where it can happen.
    pub fn description(self) -> &'static str {
        match self {
            Failure::Overflow => "this can overflow",
            Failure::Division => "the divisor can be zero",
            Failure::Shift => "this can shift by too many bits",
        }
    }
}

/// How an expression on numbers can fail. Rust checks for this where it cannot be ruled out.
pub fn failure<'tcx>(tcx: TyCtxt<'tcx>, types: &TypeckResults<'tcx>, e: &Expr<'tcx>) -> Option<Failure> {
    let checked = tcx.sess.overflow_checks();
    let (op, left, right) = match e.kind {
        // Here the minus belongs to the number.
        ExprKind::Unary(UnOp::Neg, Expr { kind: ExprKind::Lit(_), .. }) => return None,
        ExprKind::Unary(UnOp::Neg, of) => {
            let smallest = number(tcx, types.expr_ty(of)).map(Number::smallest);
            let fits = constant(tcx, types, of).is_some_and(|of| Some(of) != smallest);
            return (checked && !fits).then_some(Failure::Overflow);
        }
        ExprKind::Binary(op, left, right) => (op.node, left, right),
        ExprKind::AssignOp(op, left, right) => (op.node.into(), left, right),
        _ => return None,
    };
    let right = constant(tcx, types, right);
    match op {
        BinOpKind::Add | BinOpKind::Sub | BinOpKind::Mul => checked.then_some(Failure::Overflow),
        BinOpKind::Shl | BinOpKind::Shr => {
            let bits = number(tcx, types.expr_ty(left)).map_or(0, Number::bits);
            let fits = right.is_some_and(|by| (0..i128::from(bits)).contains(&by));
            (checked && !fits).then_some(Failure::Shift)
        }
        BinOpKind::Div | BinOpKind::Rem => right.is_none_or(|by| by == 0 || by == -1).then_some(Failure::Division),
        _ => None,
    }
}

/// The number that is written out in the source, perhaps with a minus.
fn constant<'tcx>(tcx: TyCtxt<'tcx>, types: &TypeckResults<'tcx>, e: &Expr<'tcx>) -> Option<i128> {
    let (literal, negative) = match e.kind {
        ExprKind::Lit(literal) => (literal, false),
        ExprKind::Unary(UnOp::Neg, Expr { kind: ExprKind::Lit(literal), .. }) => (*literal, true),
        _ => return None,
    };
    let number = number(tcx, types.expr_ty(e))?;
    Some(number.read(literal_bits(number, literal, negative)?))
}

/// The bits of a literal of this type.
pub fn literal_bits(number: Number, literal: Lit, negative: bool) -> Option<u64> {
    let written = match literal.node {
        LitKind::Int(n, _) => n.get() as i128,
        LitKind::Byte(byte) => byte.into(),
        LitKind::Char(char) => u32::from(char).into(),
        LitKind::Bool(bool) => bool.into(),
        LitKind::Str(..) | LitKind::ByteStr(..) | LitKind::CStr(..) | LitKind::Float(..) | LitKind::Err(_) => {
            return None;
        }
    };
    Some(number.write(if negative { written.wrapping_neg() } else { written }))
}
