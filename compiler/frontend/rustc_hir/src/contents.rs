//! What stands inside of a body, so that a walk can pass by the bodies that do not hold what it
//! looks for.
//!
//! Every item is walked once when it is finished, to index its nodes. That walk notes in
//! [`Body::contents`] what each body holds. A visitor says in `LOOKS_FOR` what it is after, and the
//! walk through a body compares the two. The functions below are the only place that says to which
//! class a node belongs.
//!
//! [`Body::contents`]: crate::Body::contents

use rustc_hir_id::ItemLocalId;

use crate::def::{DefKind, Res};
use crate::hir::*;

bitflags::bitflags! {
    /// Classes of what stands somewhere inside of a body, in the bodies inside of it too. A class
    /// that is named need not be there, but whatever is there is named.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Contents: u8 {
        /// Nodes that none of the other classes name. Every body holds some, since it is one.
        const PLAIN = 1 << 0;
        /// Whatever gets a definition of its own: items, closures, constants without a name, opaque
        /// types, and parameters of a `for<..>`.
        const DEFINITIONS = 1 << 1;
        /// Whatever refers to a parameter from outside or binds parameters itself: lifetimes that
        /// are written out, parameters of types and constants, function pointers, trait objects.
        const BOUND = 1 << 2;
        /// Structs that are built or taken apart field by field.
        const FIELDS = 1 << 3;
        /// Blocks with a label, and jumps that name a label, hand on a value or lead nowhere.
        const LABELS = 1 << 4;
        /// Attributes.
        const ATTRIBUTES = 1 << 5;
    }
}

impl Contents {
    pub fn of_expr(kind: &ExprKind<'_>) -> Self {
        match kind {
            // What becomes of the body of an `async fn` is held to the attributes of the function.
            ExprKind::Closure(Closure {
                kind: ClosureKind::Coroutine(..) | ClosureKind::CoroutineClosure(..),
                ..
            }) => Self::DEFINITIONS | Self::ATTRIBUTES,
            ExprKind::Closure(_) | ExprKind::ConstBlock(_) => Self::DEFINITIONS,
            ExprKind::Struct(..) => Self::FIELDS,
            ExprKind::Break(Destination { label: None, target_id: Ok(_) }, None)
            | ExprKind::Continue(Destination { label: None, target_id: Ok(_) }) => Self::PLAIN,
            ExprKind::Break(..) | ExprKind::Continue(_) | ExprKind::Block(_, Some(_)) => {
                Self::LABELS
            }
            ExprKind::Array(_)
            | ExprKind::Call(..)
            | ExprKind::MethodCall(..)
            | ExprKind::Use(..)
            | ExprKind::Tup(_)
            | ExprKind::Binary(..)
            | ExprKind::Unary(..)
            | ExprKind::Lit(_)
            | ExprKind::Cast(..)
            | ExprKind::Type(..)
            | ExprKind::DropTemps(_)
            | ExprKind::Let(_)
            | ExprKind::If(..)
            | ExprKind::Loop(..)
            | ExprKind::Match(..)
            | ExprKind::Block(_, None)
            | ExprKind::Assign(..)
            | ExprKind::AssignOp(..)
            | ExprKind::Field(..)
            | ExprKind::Index(..)
            | ExprKind::Path(_)
            | ExprKind::AddrOf(..)
            | ExprKind::Ret(_)
            | ExprKind::Become(_)
            | ExprKind::InlineAsm(_)
            | ExprKind::OffsetOf(..)
            | ExprKind::Repeat(..)
            | ExprKind::Yield(..)
            | ExprKind::UnsafeBinderCast(..)
            | ExprKind::Err(_) => Self::PLAIN,
        }
    }

    pub fn of_pat(kind: &PatKind<'_>) -> Self {
        match kind {
            PatKind::Struct(..) => Self::FIELDS,
            PatKind::Missing
            | PatKind::Wild
            | PatKind::Binding(..)
            | PatKind::TupleStruct(..)
            | PatKind::Or(_)
            | PatKind::Never
            | PatKind::Tuple(..)
            | PatKind::Box(_)
            | PatKind::Deref(_)
            | PatKind::Ref(..)
            | PatKind::Expr(_)
            | PatKind::Guard(..)
            | PatKind::Range(..)
            | PatKind::Slice(..)
            | PatKind::Err(_) => Self::PLAIN,
        }
    }

    pub fn of_ty<Unambig>(kind: &TyKind<'_, Unambig>) -> Self {
        match kind {
            TyKind::OpaqueDef(_) => Self::DEFINITIONS,
            TyKind::FnPtr(_)
            | TyKind::UnsafeBinder(_)
            | TyKind::TraitAscription(_)
            | TyKind::TraitObject(..) => Self::BOUND,
            TyKind::InferDelegation(_)
            | TyKind::Slice(_)
            | TyKind::Array(..)
            | TyKind::Ptr(_)
            | TyKind::Ref(..)
            | TyKind::Never
            | TyKind::Tup(_)
            | TyKind::Path(_)
            | TyKind::Err(_)
            | TyKind::Pat(..)
            | TyKind::FieldOf(..)
            | TyKind::View(..)
            | TyKind::Infer(_) => Self::PLAIN,
        }
    }

    /// What the path is that leads to `res`.
    pub fn of_path(res: Res) -> Self {
        match res {
            Res::Def(DefKind::TyParam | DefKind::ConstParam, _) => Self::BOUND,
            _ => Self::PLAIN,
        }
    }

    pub fn of_lifetime(kind: LifetimeKind) -> Self {
        match kind {
            LifetimeKind::Param(_) | LifetimeKind::Static | LifetimeKind::Error(_) => Self::BOUND,
            LifetimeKind::ImplicitObjectLifetimeDefault | LifetimeKind::Infer => Self::PLAIN,
        }
    }

    /// What is said of every body of an item, given the nodes of the item that have attributes.
    /// Those lie beside the tree, where a walk through it does not see them.
    pub fn of_attributes<'a>(mut nodes: impl Iterator<Item = &'a ItemLocalId>) -> Self {
        let is_the_item = |node: &ItemLocalId| *node == ItemLocalId::ZERO;
        if nodes.all(is_the_item) { Self::empty() } else { Self::ATTRIBUTES }
    }

    pub const OF_NESTED_ITEM: Self = Self::DEFINITIONS;
    pub const OF_NAMELESS_CONST: Self = Self::DEFINITIONS;
    pub const OF_GENERIC_PARAM: Self = Self::DEFINITIONS;
    pub const OF_CONSTRAINT: Self = Self::BOUND;
}
