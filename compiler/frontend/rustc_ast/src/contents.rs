//! What stands inside of a block, so that a walk through the crate can pass by the blocks that do
//! not hold what it looks for.
//!
//! Most walks look for something that hardly any function body has: an item, a macro call, a
//! closure. Whoever makes a block or puts something into one says in [`Block::contents`] what it
//! holds, a visitor says in `LOOKS_FOR` what it is after, and the walk compares the two. The
//! functions below are the only place that says to which class a node belongs.

use rustc_data_structures::fx::FxHashSet;
use rustc_macros::{Decodable, Encodable};
use rustc_span::{Spanned, sym};

use crate::ast::*;
use crate::token::{Lit, LitKind};
use crate::visit::{self, Visitor};

/// Classes of what stands somewhere inside of a block, however deep. A class that is named need
/// not be there, but whatever is there is named.
#[derive(Clone, Copy, PartialEq, Eq, Encodable, Decodable)]
pub struct Contents(u8);

bitflags::bitflags! {
    impl Contents: u8 {
        /// Expressions, statements, patterns and types that none of the other classes name. Every
        /// block holds some, since it is one itself.
        const PLAIN = 1 << 0;
        /// Items. What stands inside of them can be anything.
        const ITEMS = 1 << 1;
        /// Macro calls, and the places that wait for what a macro turns into.
        const MACROS = 1 << 2;
        /// Attributes, doc comments among them. While macros are being expanded, what stands
        /// behind an attribute may have become a place that waits for what a macro turns into.
        const ATTRIBUTES = 1 << 3;
        /// What gets a definition of its own without being an item: closures, constants without a
        /// name, parameters of a `for<..>` and `impl Trait`.
        const DEFINITIONS = 1 << 4;
        /// Syntax that is held to rules which the parser leaves to others.
        const RULED = 1 << 5;
        /// Nodes that still need the number that they keep, see [`NodeId::is_unsettled`]. All
        /// blocks say so, except for function bodies whose nodes keep the numbers that the parser
        /// has given them. Once all macros are expanded, this says nothing any more.
        const UNSETTLED = 1 << 6;
        /// Syntax that a lint on the syntax tree may speak about: what could have been left out,
        /// what is easily read in another way than it is meant, and `unsafe`.
        const LINTED = 1 << 7;
    }
}
rustc_data_structures::external_bitflags_debug! { Contents }

impl Contents {
    pub fn of_expr(kind: &ExprKind) -> Self {
        match kind {
            ExprKind::MacCall(_) => Self::MACROS,
            ExprKind::Closure(_) => Self::DEFINITIONS | Self::RULED,
            ExprKind::Gen(..) => Self::DEFINITIONS,
            ExprKind::TryBlock(..) => Self::RULED,
            ExprKind::Lit(Lit {
                kind: LitKind::Float | LitKind::Integer,
                suffix: Some(sym::f16 | sym::f128),
                ..
            }) => Self::RULED,
            ExprKind::Unary(UnOp::Neg, operand) => match operand.kind {
                ExprKind::Unary(UnOp::Neg, _) | ExprKind::MethodCall(_) => Self::LINTED,
                _ => Self::PLAIN,
            },
            ExprKind::Block(block, _) => match block.rules {
                BlockCheckMode::Unsafe(_) => Self::LINTED,
                BlockCheckMode::Default => Self::PLAIN,
            },
            ExprKind::While(condition, ..) if matches!(condition.kind, ExprKind::Lit(_)) => {
                Self::LINTED
            }
            ExprKind::If(operand, ..)
            | ExprKind::While(operand, ..)
            | ExprKind::ForLoop(ForLoop { iter: operand, .. })
            | ExprKind::Let(_, operand, ..)
            | ExprKind::Index(_, operand, _)
            | ExprKind::Assign(_, operand, _)
            | ExprKind::AssignOp(_, _, operand)
            | ExprKind::Break(_, Some(operand))
            | ExprKind::Ret(Some(operand)) => Self::of_operand(operand),
            ExprKind::Match(operand, arms, _) => {
                let in_parens = |arm: &Arm| arm.body.as_deref().is_some_and(is_in_parens);
                if arms.iter().any(in_parens) { Self::LINTED } else { Self::of_operand(operand) }
            }
            ExprKind::Call(_, operands) => Self::of_operands(operands),
            ExprKind::MethodCall(call) => Self::of_operands(&call.args),
            ExprKind::Array(_)
            | ExprKind::ConstBlock(_)
            | ExprKind::Tup(_)
            | ExprKind::Binary(..)
            | ExprKind::Unary(..)
            | ExprKind::Move(..)
            | ExprKind::Lit(_)
            | ExprKind::Cast(..)
            | ExprKind::Type(..)
            | ExprKind::Loop(..)
            | ExprKind::Await(..)
            | ExprKind::Use(..)
            | ExprKind::Field(..)
            | ExprKind::Range(..)
            | ExprKind::Underscore
            | ExprKind::Path(..)
            | ExprKind::AddrOf(..)
            | ExprKind::Break(_, None)
            | ExprKind::Continue(_)
            | ExprKind::Ret(None)
            | ExprKind::InlineAsm(_)
            | ExprKind::OffsetOf(..)
            | ExprKind::Struct(_)
            | ExprKind::Repeat(..)
            | ExprKind::Paren(_)
            | ExprKind::Try(_)
            | ExprKind::Yield(_)
            | ExprKind::Yeet(_)
            | ExprKind::Become(_)
            | ExprKind::IncludedBytes(_)
            | ExprKind::FormatArgs(_)
            | ExprKind::UnsafeBinderCast(..)
            | ExprKind::DirectConstArg(_)
            | ExprKind::Err(_)
            | ExprKind::Dummy => Self::PLAIN,
        }
    }

    fn of_operands(operands: &[Box<Expr>]) -> Self {
        operands.iter().fold(Self::PLAIN, |found, operand| found | Self::of_operand(operand))
    }

    /// For an expression that ends where something else ends, so that it needs neither parentheses
    /// nor braces.
    fn of_operand(operand: &Expr) -> Self {
        let in_braces = |block: &Block| {
            matches!(block.stmts.as_slice(), [Stmt { kind: StmtKind::Expr(_), .. }])
        };
        match &operand.kind {
            ExprKind::Paren(_) => Self::LINTED,
            ExprKind::Block(block, None) if in_braces(block) => Self::LINTED,
            _ => Self::PLAIN,
        }
    }

    pub fn of_pat(kind: &PatKind) -> Self {
        match kind {
            PatKind::MacCall(_) => Self::MACROS,
            PatKind::Box(_) | PatKind::Slice(_) => Self::RULED,
            PatKind::Paren(_)
            | PatKind::Range(
                ..,
                Spanned { node: RangeEnd::Included(RangeSyntax::DotDotDot), .. },
            ) => Self::LINTED,
            PatKind::Missing
            | PatKind::Wild
            | PatKind::Ident(..)
            | PatKind::Struct(..)
            | PatKind::TupleStruct(..)
            | PatKind::Or(_)
            | PatKind::Path(..)
            | PatKind::Tuple(_)
            | PatKind::Deref(_)
            | PatKind::Ref(..)
            | PatKind::Expr(_)
            | PatKind::Range(..)
            | PatKind::Rest
            | PatKind::Never
            | PatKind::Guard(..)
            | PatKind::Err(_) => Self::PLAIN,
        }
    }

    pub fn of_ty(kind: &TyKind) -> Self {
        match kind {
            TyKind::MacCall(_) => Self::MACROS,
            TyKind::ImplTrait(..) => Self::DEFINITIONS | Self::RULED,
            TyKind::TraitObject(bounds, _) => {
                let in_parens = |bound: &GenericBound| {
                    matches!(bound, GenericBound::Trait(PolyTraitRef { parens: Parens::Yes, .. }))
                };
                if bounds.iter().any(in_parens) { Self::RULED | Self::LINTED } else { Self::RULED }
            }
            TyKind::FnPtr(_)
            | TyKind::UnsafeBinder(_)
            | TyKind::Never
            | TyKind::Pat(..)
            | TyKind::View(..) => Self::RULED,
            TyKind::Paren(_) => Self::LINTED,
            TyKind::Slice(_)
            | TyKind::Array(..)
            | TyKind::Ptr(_)
            | TyKind::Ref(..)
            | TyKind::PinnedRef(..)
            | TyKind::Tup(_)
            | TyKind::Path(..)
            | TyKind::Infer
            | TyKind::ImplicitSelf
            | TyKind::CVarArgs
            | TyKind::FieldOf(..)
            | TyKind::DirectConstArg(_)
            | TyKind::Dummy
            | TyKind::Err(_) => Self::PLAIN,
        }
    }

    pub fn of_stmt(stmt: &Stmt) -> Self {
        match &stmt.kind {
            StmtKind::Item(_) => Self::all(),
            StmtKind::MacCall(_) => Self::MACROS,
            StmtKind::Let(local) => local.kind.init().map_or(Self::PLAIN, Self::of_operand),
            StmtKind::Expr(operand) => Self::of_operand(operand),
            StmtKind::Semi(_) => Self::PLAIN,
            // A macro call that ends in a semicolon leaves one behind that stands nowhere.
            StmtKind::Empty if stmt.span.is_dummy() => Self::PLAIN,
            StmtKind::Empty => Self::LINTED,
        }
    }

    pub fn of_generic_args(args: &GenericArgs) -> Self {
        match args {
            GenericArgs::AngleBracketed(AngleBracketedArgs { args, .. }) => {
                let is_constraint = |arg| matches!(arg, &AngleBracketedArg::Constraint(_));
                if args.iter().any(is_constraint) { Self::RULED } else { Self::PLAIN }
            }
            GenericArgs::Parenthesized(_) | GenericArgs::ParenthesizedElided(_) => Self::RULED,
        }
    }

    pub const OF_ANON_CONST: Self = Self::DEFINITIONS;
    pub const OF_GENERIC_PARAM: Self = Self::DEFINITIONS;
}

fn is_in_parens(expr: &Expr) -> bool {
    matches!(expr.kind, ExprKind::Paren(_))
}

/// Stops the compiler if a block holds something that it does not say, or if a node has no
/// number of its own.
pub fn check(krate: &Crate) {
    let mut count = Count { found: Contents::PLAIN, numbers: FxHashSet::default() };
    visit::walk_crate(&mut count, krate);
}

/// Looks at everything to find out what blocks hold.
struct Count {
    /// What has been found since the block began that is being walked.
    found: Contents,
    /// The numbers of the nodes so far.
    numbers: FxHashSet<NodeId>,
}

impl<'a> Visitor<'a> for Count {
    fn visit_id(&mut self, id: NodeId) {
        assert!(id != DUMMY_NODE_ID, "a node has no number");
        assert!(self.numbers.insert(id), "two nodes have the number {id}");
    }

    fn visit_block(&mut self, block: &'a Block) {
        let around = std::mem::replace(&mut self.found, Contents::PLAIN);
        visit::walk_block(self, block);
        assert!(
            block.contents.contains(self.found),
            "the block at {:?} says that it holds {:?}, but it holds {:?}",
            block.span,
            block.contents,
            self.found
        );
        self.found |= around;
    }

    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        self.found |= Contents::of_stmt(stmt);
        // The empty statement that a macro call leaves behind for its semicolon has no number, and
        // nobody asks it for one.
        if !matches!(stmt.kind, StmtKind::Empty) || stmt.id != DUMMY_NODE_ID {
            visit::walk_stmt(self, stmt);
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        self.found |= Contents::of_expr(&expr.kind);
        visit::walk_expr(self, expr);
    }

    fn visit_pat(&mut self, pat: &'a Pat) {
        self.found |= Contents::of_pat(&pat.kind);
        visit::walk_pat(self, pat);
    }

    fn visit_ty(&mut self, ty: &'a Ty) {
        self.found |= Contents::of_ty(&ty.kind);
        visit::walk_ty(self, ty);
    }

    fn visit_generic_args(&mut self, args: &'a GenericArgs) {
        self.found |= Contents::of_generic_args(args);
        visit::walk_generic_args(self, args);
    }

    fn visit_anon_const(&mut self, constant: &'a AnonConst) {
        self.found |= Contents::OF_ANON_CONST;
        visit::walk_anon_const(self, constant);
    }

    fn visit_generic_param(&mut self, param: &'a GenericParam) {
        self.found |= Contents::OF_GENERIC_PARAM;
        visit::walk_generic_param(self, param);
    }

    fn visit_attribute(&mut self, attr: &'a Attribute) {
        self.found |= Contents::ATTRIBUTES;
        visit::walk_attribute(self, attr);
    }
}
