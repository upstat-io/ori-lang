//! Choices.
//!
//! A condition does not become a value first. `a && b` jumps out where `a` fails, so that behind the condition it is
//! known that both hold. That is what decides whether a variable has a value that is only set inside of a condition.

use ori_graph::{Exit, Left, Slot, Target};
use rustc_hir::{BinOpKind, Expr, ExprKind, UnOp};

use super::Lower;

impl<'tcx> Lower<'_, 'tcx> {
    pub(super) fn choice(
        &mut self,
        e: &Expr<'tcx>,
        condition: &'tcx Expr<'tcx>,
        then: &'tcx Expr<'tcx>,
        otherwise: Option<&'tcx Expr<'tcx>>,
        result: Option<Slot>,
    ) -> Result<(), Left> {
        let whole = self.flow.begin_block();
        let ran = self.either(e, condition, then, otherwise, result, whole.target());
        self.flow.end_block(whole, ran)
    }

    fn either(
        &mut self,
        e: &Expr<'tcx>,
        condition: &'tcx Expr<'tcx>,
        then: &'tcx Expr<'tcx>,
        otherwise: Option<&'tcx Expr<'tcx>>,
        result: Option<Slot>,
        behind: Target,
    ) -> Result<(), Left> {
        let first = self.flow.begin_block();
        let ran = self
            .holds(condition, first.target())
            .and_then(|()| self.give(then, result))
            .and_then(|()| Err(self.flow.jump(Exit::Out(behind))));
        self.flow.end_block(first, ran)?;
        match otherwise {
            Some(otherwise) => self.give(otherwise, result)?,
            None => self.put(e.span.shrink_to_hi(), None, result),
        }
        Ok(())
    }

    /// Goes on where a condition holds, and jumps out where it does not.
    fn holds(&mut self, condition: &'tcx Expr<'tcx>, otherwise: Target) -> Result<(), Left> {
        match condition.kind {
            ExprKind::DropTemps(condition) => self.holds(condition, otherwise),
            ExprKind::Unary(UnOp::Not, condition) => self.fails(condition, otherwise),
            ExprKind::Binary(op, left, right) if op.node == BinOpKind::And => {
                self.holds(left, otherwise)?;
                self.holds(right, otherwise)
            }
            ExprKind::Binary(op, left, right) if op.node == BinOpKind::Or => {
                let either = self.flow.begin_block();
                let ran = self.fails(left, either.target()).and_then(|()| self.holds(right, otherwise));
                self.flow.end_block(either, ran)
            }
            _ => {
                let value = self.value(condition)?;
                self.at(condition.span);
                let fork = self.flow.fork(value, 2);
                self.flow.enter(&fork, 0);
                let left = self.flow.jump(Exit::Out(otherwise));
                self.flow.leave(&fork, Err(left));
                self.flow.enter(&fork, 1);
                self.flow.leave(&fork, Ok(()));
                self.flow.join(fork)
            }
        }
    }

    /// Goes on where a condition does not hold, and jumps out where it does.
    fn fails(&mut self, condition: &'tcx Expr<'tcx>, otherwise: Target) -> Result<(), Left> {
        let block = self.flow.begin_block();
        let ran = self.holds(condition, block.target()).and_then(|()| Err(self.flow.jump(Exit::Out(otherwise))));
        self.flow.end_block(block, ran)
    }

    /// `&&` or `||` where it is no condition: its value is that of the right side, unless the left side settles it.
    pub(super) fn lazy(
        &mut self,
        e: &Expr<'tcx>,
        op: BinOpKind,
        left: &'tcx Expr<'tcx>,
        right: &'tcx Expr<'tcx>,
        result: Option<Slot>,
    ) -> Result<(), Left> {
        let whole = self.flow.begin_block();
        let settled = self.flow.begin_block();
        let ran =
            if op == BinOpKind::And { self.fails(left, settled.target()) } else { self.holds(left, settled.target()) };
        let ran = ran.and_then(|()| {
            self.at(e.span);
            let boolean = self.flow.builder.bool_type();
            let value = self.flow.builder.constant(boolean, (op == BinOpKind::Or).into());
            self.put(e.span, Some(value), result);
            Err(self.flow.jump(Exit::Out(whole.target())))
        });
        let ran = self.flow.end_block(settled, ran).and_then(|()| self.give(right, result));
        self.flow.end_block(whole, ran)
    }
}
