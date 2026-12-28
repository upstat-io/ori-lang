//! What a node does.

use crate::columns::column_enum;
use crate::{Kinds, TypeKind};

column_enum! {
/// The operation of a node. Unless said otherwise, whole numbers wrap around, and whether an operation is signed
/// follows from the type of its first input.
///
/// @contract operation.kind implements
Op {
    /// A choice. The input, a number `v`, selects the region that runs, and what that gives becomes the outputs. The
    /// node's immediate is its first region.
    Gamma,
    /// A loop that tests at its end. The inputs are what its variables start with, and become the arguments of its
    /// region. The region's first result says whether to go round again. The others are the arguments of the next round,
    /// or the outputs after the last one. What stays the same in every round is no variable: the region sees it anyway.
    /// The node's immediate is its region.
    Theta,

    /// A constant. The immediate is its place in `const_bits`.
    Const,
    /// A value nobody looks at, for example what a result holds on a way out that does not need it, or a variable that
    /// was declared without a value.
    Undef,
    /// Puts values together into a tuple. Without inputs it is `()`.
    Tuple,

    Add,
    Sub,
    Mul,
    /// Undefined for a zero divisor and for the smallest number divided by -1. It has no order among effects, so where
    /// that can happen, one of its inputs must come out of the choice that rules it out. The same holds for `Rem`.
    Div,
    Rem,
    And,
    Or,
    Xor,
    /// Shifts use only as many low bits of the second input, an unsigned 32-bit number, as the first one's width needs.
    Shl,
    Shr,
    Neg,
    Not,

    /// Like `Add`, `Sub` and `Mul`, with a second output that says whether the exact result did not fit.
    AddOverflow,
    SubOverflow,
    MulOverflow,

    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,

    /// Turns a number, `bool` or `char` into another number type as Rust's `as` does.
    Cast,

    /// Calls a function. Inputs: the function, its arguments, the state. Outputs: its results, the new state.
    Call,
    /// Ends the program at once with an illegal instruction. Input and output: the state.
    Abort,
}
}

/// Which types may stand at one place of an operation.
#[derive(Clone, Copy)]
pub(crate) enum Fits {
    /// Only the type of the first input.
    Same,
    /// Every type of these kinds.
    Any(Kinds),
}

const SAME: Fits = Fits::Same;
const INTEGER: Fits = Fits::Any(Kinds::INTEGERS);
const UNSIGNED: Fits = Fits::Any(Kinds::of(&[TypeKind::Uint]));
const SIGNED: Fits = Fits::Any(Kinds::of(&[TypeKind::Int]));
const BITS: Fits = Fits::Any(Kinds::of(&[TypeKind::Int, TypeKind::Uint, TypeKind::Bool]));
const SCALAR: Fits = Fits::Any(Kinds::SCALARS);
const BOOL: Fits = Fits::Any(Kinds::of(&[TypeKind::Bool]));
const STATE: Fits = Fits::Any(Kinds::of(&[TypeKind::State]));

impl Op {
    /// What the operation takes and gives, if that does not depend on the node.
    pub(crate) fn signature(self) -> Option<(&'static [Fits], &'static [Fits])> {
        Some(match self {
            Op::Const => (&[], &[SCALAR]),
            Op::Undef => (&[], &[Fits::Any(Kinds::ANY)]),
            Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Rem => (&[INTEGER, SAME], &[SAME]),
            Op::And | Op::Or | Op::Xor => (&[BITS, SAME], &[SAME]),
            Op::Shl | Op::Shr => (&[INTEGER, UNSIGNED], &[SAME]),
            Op::Neg => (&[SIGNED], &[SAME]),
            Op::Not => (&[BITS], &[SAME]),
            Op::AddOverflow | Op::SubOverflow | Op::MulOverflow => (&[INTEGER, SAME], &[SAME, BOOL]),
            Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge => (&[SCALAR, SAME], &[BOOL]),
            Op::Cast => (&[SCALAR], &[SCALAR]),
            Op::Abort => (&[STATE], &[STATE]),
            Op::Gamma | Op::Theta | Op::Tuple | Op::Call => return None,
        })
    }

    #[inline]
    pub fn is_structural(self) -> bool {
        matches!(self, Op::Gamma | Op::Theta)
    }

    #[inline]
    pub fn is_comparison(self) -> bool {
        matches!(self, Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge)
    }

    pub fn name(self) -> String {
        format!("{self:?}").to_lowercase()
    }
}
