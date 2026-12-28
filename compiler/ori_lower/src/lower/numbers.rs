//! Literals and operators on numbers.

use ori_graph::{Left, Number, Op, TypeKind, Value};
use rustc_hir::{BinOpKind, Expr, ExprKind, Lit, UnOp};
use rustc_middle::span_bug;

use super::{Lower, SUPPORTED};
use crate::failure::{Failure, failure, literal_bits};
use crate::types::number;

impl<'tcx> Lower<'_, 'tcx> {
    pub(super) fn literal(&mut self, e: &Expr<'tcx>, literal: Lit, negative: bool) -> Value {
        self.at(e.span);
        let number = number(self.tcx, self.types.expr_ty(e)).expect(SUPPORTED);
        let bits = literal_bits(number, literal, negative).expect(SUPPORTED);
        self.number(number, bits.into())
    }

    fn number(&mut self, number: Number, value: i128) -> Value {
        let ty = self.flow.builder.ty(number.kind, number.size, "", &[]);
        self.flow.builder.constant(ty, number.write(value))
    }

    pub(super) fn unary(&mut self, e: &Expr<'tcx>, op: UnOp, of: &'tcx Expr<'tcx>) -> Result<Value, Left> {
        if let (UnOp::Neg, ExprKind::Lit(literal)) = (op, of.kind) {
            return Ok(self.literal(e, literal, true));
        }
        let value = self.value(of)?;
        self.at(e.span);
        let ty = self.flow.builder.type_of(value);
        let op = match op {
            UnOp::Not => Op::Not,
            UnOp::Neg => Op::Neg,
            UnOp::Deref => span_bug!(e.span, "{SUPPORTED}, and a reference is not"),
        };
        if failure(self.tcx, self.types, e).is_some() {
            let number = self.flow.builder.number(value);
            let smallest = self.number(number, number.smallest());
            let failed = self.compare(Op::Eq, value, smallest);
            self.flow.abort_if(failed, None);
        }
        Ok(self.flow.builder.value(op, &[value], ty))
    }

    pub(super) fn binary(
        &mut self,
        e: &Expr<'tcx>,
        op: BinOpKind,
        left: &'tcx Expr<'tcx>,
        right: &'tcx Expr<'tcx>,
    ) -> Result<Value, Left> {
        let left = self.value(left)?;
        let right = self.value(right)?;
        self.at(e.span);
        Ok(self.operate(e, op, left, right))
    }

    /// What an operator gives for two numbers, after the checks that Rust asks for.
    pub(super) fn operate(&mut self, e: &Expr<'tcx>, op: BinOpKind, a: Value, mut b: Value) -> Value {
        let number = self.flow.builder.number(a);
        let ty = self.flow.builder.type_of(a);
        match failure(self.tcx, self.types, e) {
            Some(Failure::Overflow) => {
                let op = match op {
                    BinOpKind::Add => Op::AddOverflow,
                    BinOpKind::Sub => Op::SubOverflow,
                    BinOpKind::Mul => Op::MulOverflow,
                    _ => span_bug!(e.span, "this operator cannot overflow"),
                };
                let boolean = self.flow.builder.bool_type();
                let node = self.flow.builder.node(op, 0, &[a, b], &[ty, boolean]);
                self.flow.abort_if(self.flow.builder.output(node, 1), None);
                return self.flow.builder.output(node, 0);
            }
            Some(Failure::Shift) => {
                // A negative number of places is a large one without its sign.
                let unsigned = Number { kind: TypeKind::Uint, ..self.flow.builder.number(b) };
                let by = self.convert(b, unsigned);
                let bits = self.number(unsigned, number.bits().into());
                let failed = self.compare(Op::Ge, by, bits);
                self.flow.abort_if(failed, None);
            }
            Some(Failure::Division) => b = self.divisor(a, b),
            None => {}
        }
        if let BinOpKind::Shl | BinOpKind::Shr = op {
            b = self.convert(b, Number { kind: TypeKind::Uint, size: 4 });
        }
        let op = match op {
            BinOpKind::Add => Op::Add,
            BinOpKind::Sub => Op::Sub,
            BinOpKind::Mul => Op::Mul,
            BinOpKind::Div => Op::Div,
            BinOpKind::Rem => Op::Rem,
            BinOpKind::BitAnd => Op::And,
            BinOpKind::BitOr => Op::Or,
            BinOpKind::BitXor => Op::Xor,
            BinOpKind::Shl => Op::Shl,
            BinOpKind::Shr => Op::Shr,
            BinOpKind::Eq => return self.compare(Op::Eq, a, b),
            BinOpKind::Ne => return self.compare(Op::Ne, a, b),
            BinOpKind::Lt => return self.compare(Op::Lt, a, b),
            BinOpKind::Le => return self.compare(Op::Le, a, b),
            BinOpKind::Gt => return self.compare(Op::Gt, a, b),
            BinOpKind::Ge => return self.compare(Op::Ge, a, b),
            BinOpKind::And | BinOpKind::Or => span_bug!(e.span, "this operator does not always run both sides"),
        };
        self.flow.builder.value(op, &[a, b], ty)
    }

    fn compare(&mut self, op: Op, a: Value, b: Value) -> Value {
        let boolean = self.flow.builder.bool_type();
        self.flow.builder.value(op, &[a, b], boolean)
    }

    /// The divisor, once it is certain that the division is defined.
    fn divisor(&mut self, a: Value, b: Value) -> Value {
        let number = self.flow.builder.number(b);
        let zero = self.number(number, 0);
        let is_zero = self.compare(Op::Eq, b, zero);
        let b = self.unless(is_zero, b);
        if !number.kind.is_signed() {
            return b;
        }
        let (smallest, minus_one) = (self.number(number, number.smallest()), self.number(number, -1));
        let (is_smallest, is_minus_one) = (self.compare(Op::Eq, a, smallest), self.compare(Op::Eq, b, minus_one));
        let boolean = self.flow.builder.bool_type();
        let does_not_fit = self.flow.builder.value(Op::And, &[is_smallest, is_minus_one], boolean);
        self.unless(does_not_fit, b)
    }

    /// Ends the program if something has failed, and gives the value back if not.
    fn unless(&mut self, failed: Value, value: Value) -> Value {
        self.flow.abort_if(failed, Some(value)).expect("it gives back what it is given")
    }

    pub(super) fn cast(&mut self, e: &Expr<'tcx>, from: &'tcx Expr<'tcx>) -> Result<Value, Left> {
        let value = self.value(from)?;
        self.at(e.span);
        let ty = self.ty(self.types.expr_ty(e));
        if self.flow.builder.type_of(value) == ty {
            return Ok(value);
        }
        Ok(self.flow.builder.value(Op::Cast, &[value], ty))
    }

    fn convert(&mut self, value: Value, to: Number) -> Value {
        if self.flow.builder.number(value) == to {
            return value;
        }
        let ty = self.flow.builder.ty(to.kind, to.size, "", &[]);
        self.flow.builder.value(Op::Cast, &[value], ty)
    }
}
