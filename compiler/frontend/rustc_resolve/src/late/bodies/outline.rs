//! Tells which names in the body of a function are variables of its own, and which come from around
//! it. That needs nothing but the body, so any number of bodies can be looked at side by side.

use std::hash::{Hash, Hasher};
use std::mem;

use rustc_ast::visit::LifetimeCtxt;
use rustc_ast::*;
use rustc_data_structures::fx::{FxHashMap, FxHasher};
use rustc_data_structures::sync::par_map;
use rustc_hir::PrimTy;
use rustc_middle::ty::{BodyName, BodyNames};
use rustc_span::{DUMMY_SP, Ident, Symbol, SyntaxContext, kw, sym};

use crate::late::{IsRepeatExpr, PathSource};

/// How many bodies are looked at one after the other. A few are not worth the way to another
/// thread.
const BODIES_AT_ONCE: usize = 32;

/// The names in the body of a function, as far as the body tells what they mean.
///
/// Only what most bodies are made of is understood. A body with anything else in it has no outline,
/// and neither has one that somebody has to be told about, for instance because nobody uses a label
/// in it.
pub(super) struct Outline<'ast> {
    /// What each node means. Whatever comes from around the body is recorded for the first node
    /// that uses it.
    pub names: BodyNames,
    /// What the body takes from around it, in the order in which it does.
    pub uses: Box<[Use<'ast>]>,
    /// The names of its variables, each once.
    pub variables: Box<[Ident]>,
}

/// Something that a body takes from around it.
#[derive(Clone, Copy)]
pub(super) struct Use<'ast> {
    pub what: Taken<'ast>,
    /// The closure whose parameters it stands in, if it does.
    pub parameter_of: Option<NodeId>,
}

#[derive(Clone, Copy)]
pub(super) enum Taken<'ast> {
    /// What a path means, which is to be recorded for the node.
    Path { node: NodeId, path: &'ast Path, place: Place },
    /// The same as before, when the path was recorded for the node called `first`. Another use can
    /// still leave out other lifetimes.
    Again { first: NodeId, path: &'ast Path, place: Place },
    /// A constant or a variant without fields, named by a pattern that could also declare a
    /// variable.
    Constant { node: NodeId, name: Ident },
    /// The traits that have something of this name.
    Traits { node: NodeId, name: Ident },
    /// The lifetime that this reference leaves out.
    Reference(&'ast Ty),
    /// A lifetime that is written down but not declared by anybody.
    Lifetime(&'ast Lifetime, LifetimeCtxt),
    /// The path that says how long an array is, or that stands for a constant among the generic
    /// arguments.
    Length(&'ast AnonConst, IsRepeatExpr),
}

/// The kinds of places where a path can stand in a body, by what is expected there.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Place {
    Expr,
    Pattern,
    TupleStruct,
    Struct,
    Type,
}

impl Place {
    /// The same for everybody who resolves paths, without the details that are for messages.
    pub(super) fn source<'ra>(self) -> PathSource<'static, 'static, 'ra> {
        match self {
            Place::Expr => PathSource::Expr(None),
            Place::Pattern => PathSource::Pat,
            Place::TupleStruct => PathSource::TupleStruct(DUMMY_SP, &[]),
            Place::Struct => PathSource::Struct(None),
            Place::Type => PathSource::Type,
        }
    }
}

/// Makes the outlines of all these bodies, each with the number of its body. `None` is for a body
/// that has no outline.
pub(super) fn outlines<'ast>(
    bodies: &[&'ast Block],
) -> impl Iterator<Item = (NodeId, Option<Outline<'ast>>)> {
    let parts: Vec<Vec<(NodeId, Option<Outline<'ast>>)>> =
        par_map(bodies.chunks(BODIES_AT_ONCE), |bodies| {
            let mut walk = Walk::default();
            bodies.iter().map(|body| (body.id, walk.outline(body))).collect()
        });
    parts.into_iter().flatten()
}

/// A body has something in it that is not understood here.
struct Unusual;

type Result = std::result::Result<(), Unusual>;

/// A name as the variables of a body are told apart: names that come out of a macro are others than
/// those around its call.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Name(Symbol, SyntaxContext);

/// What a name is looked up for.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Role {
    Path(Place),
    Constant,
    Traits,
    /// Whether it is free to be declared as a variable.
    Variable,
}

#[derive(Clone, Copy)]
struct Variable {
    /// The pattern that declares it.
    node: NodeId,
    /// Counts the patterns with everything in them, so that nobody declares a name twice in one.
    pattern: u32,
}

/// A variable of the pattern that is being walked.
#[derive(Clone, Copy)]
struct Declared {
    ident: Ident,
    name: Name,
    mode: BindingMode,
    node: NodeId,
}

struct KnownLabel {
    name: Name,
    /// The loop or block that it stands in front of.
    target: NodeId,
    used: bool,
}

/// Walks one body after the other. The tables stay for the next one, only what is in them goes.
#[derive(Default)]
struct Walk<'ast> {
    names: Vec<(NodeId, BodyName)>,
    uses: Vec<Use<'ast>>,
    variables: Vec<Ident>,

    /// The variables that can be named at this point.
    visible: FxHashMap<Name, Variable>,
    /// What the variables since the start of the body have hidden, the latest last.
    hidden: Vec<(Name, Option<Variable>)>,
    patterns: u32,
    declared: Vec<Declared>,

    labels: Vec<KnownLabel>,
    /// How many of the labels are outside of the closure that is being walked.
    unreachable_labels: usize,

    /// The first node that has looked up a name for something.
    first: FxHashMap<(Name, Role), NodeId>,
    /// The first path of several names that has this hash.
    first_paths: FxHashMap<u64, (NodeId, &'ast Path, Place)>,
    parameter_of: Option<NodeId>,

    /// Whether a name begins as those of constants do.
    constant_names: FxHashMap<Symbol, bool>,
    /// The context of the last name. That of the next one is often the same.
    last_context: Option<(SyntaxContext, Context)>,
}

/// What the context of a name says about it.
#[derive(Clone, Copy)]
struct Context {
    /// The same for all names that can mean the same variable.
    of_variables: SyntaxContext,
    /// Whether a `macro` has written the name, so that it means what it does at the place of that
    /// one. Those of `macro_rules!` only do so for variables and labels.
    is_from_elsewhere: bool,
}

impl<'ast> Walk<'ast> {
    fn outline(&mut self, body: &'ast Block) -> Option<Outline<'ast>> {
        self.names.clear();
        self.uses.clear();
        self.variables.clear();
        self.visible.clear();
        self.hidden.clear();
        self.declared.clear();
        self.labels.clear();
        self.unreachable_labels = 0;
        self.first.clear();
        self.first_paths.clear();
        self.parameter_of = None;

        self.block(body).ok()?;
        Some(Outline {
            names: BodyNames::new(&self.names),
            uses: self.uses.as_slice().into(),
            variables: self.variables.as_slice().into(),
        })
    }

    /// Walks something whose variables can only be named inside of it.
    fn scope(&mut self, walk: impl FnOnce(&mut Self) -> Result) -> Result {
        let start = self.hidden.len();
        walk(self)?;
        for (name, hidden) in self.hidden.drain(start..).rev() {
            match hidden {
                Some(variable) => self.visible.insert(name, variable),
                None => self.visible.remove(&name),
            };
        }
        Ok(())
    }

    fn block(&mut self, block: &'ast Block) -> Result {
        self.scope(|this| block.stmts.iter().try_for_each(|stmt| this.stmt(stmt)))
    }

    fn stmt(&mut self, stmt: &'ast Stmt) -> Result {
        match &stmt.kind {
            StmtKind::Let(local) => {
                self.optional(&local.ty, Self::ty)?;
                if let Some((init, els)) = local.kind.init_else_opt() {
                    self.expr(init)?;
                    if let Some(els) = els {
                        self.block(els)?;
                    }
                }
                self.declare(&local.pat)
            }
            StmtKind::Expr(expr) | StmtKind::Semi(expr) => self.expr(expr),
            StmtKind::Empty => Ok(()),
            StmtKind::Item(_) | StmtKind::MacCall(_) => Err(Unusual),
        }
    }

    fn expr(&mut self, expr: &'ast Expr) -> Result {
        match &expr.kind {
            ExprKind::Path(None, path) => self.path(expr.id, path, Place::Expr),
            ExprKind::Lit(_) | ExprKind::IncludedBytes(_) | ExprKind::Underscore => Ok(()),
            ExprKind::Array(exprs) | ExprKind::Tup(exprs) => self.exprs(exprs),
            ExprKind::Call(callee, arguments) => {
                self.expr(callee)?;
                self.exprs(arguments)
            }
            ExprKind::MethodCall(call) => {
                self.traits(expr.id, call.seg.ident)?;
                self.expr(&call.receiver)?;
                self.exprs(&call.args)?;
                self.generic_args(&call.seg)
            }
            ExprKind::Field(base, field) => {
                self.traits(expr.id, *field)?;
                self.expr(base)
            }
            ExprKind::Binary(_, left, right)
            | ExprKind::Assign(left, right, _)
            | ExprKind::AssignOp(_, left, right)
            | ExprKind::Index(left, right, _) => {
                self.expr(left)?;
                self.expr(right)
            }
            ExprKind::Unary(_, inner)
            | ExprKind::AddrOf(_, _, inner)
            | ExprKind::Paren(inner)
            | ExprKind::Try(inner)
            | ExprKind::Become(inner) => self.expr(inner),
            ExprKind::Cast(inner, ty) | ExprKind::Type(inner, ty) => {
                self.expr(inner)?;
                self.ty(ty)
            }
            ExprKind::Range(start, end, _) => {
                self.optional(start, Self::expr)?;
                self.optional(end, Self::expr)
            }
            ExprKind::Ret(value) => self.optional(value, Self::expr),
            ExprKind::Break(label, value) => {
                self.jump(expr.id, label)?;
                self.optional(value, Self::expr)
            }
            ExprKind::Continue(label) => self.jump(expr.id, label),
            ExprKind::Struct(new) => self.new_struct(expr.id, new),
            ExprKind::Repeat(element, count) => {
                self.expr(element)?;
                self.length(count, IsRepeatExpr::Yes)
            }
            ExprKind::FormatArgs(format) => format
                .arguments
                .all_args()
                .iter()
                .try_for_each(|argument| self.expr(&argument.expr)),

            ExprKind::Let(pat, scrutinee, _, Recovered::No) => {
                self.expr(scrutinee)?;
                self.declare(pat)
            }
            ExprKind::If(condition, then, els) => {
                self.scope(|this| {
                    this.expr(condition)?;
                    this.block(then)
                })?;
                self.optional(els, Self::expr)
            }
            ExprKind::Match(scrutinee, arms, _) => {
                self.expr(scrutinee)?;
                arms.iter().try_for_each(|arm| self.arm(arm))
            }
            ExprKind::Block(block, label) => {
                self.labeled(label, block.id, |this| this.block(block))
            }
            ExprKind::Loop(body, label, _) => self.labeled(label, expr.id, |this| this.block(body)),
            ExprKind::While(condition, body, label) => self.labeled(label, expr.id, |this| {
                this.scope(|this| {
                    this.expr(condition)?;
                    this.block(body)
                })
            }),
            ExprKind::ForLoop(each) => {
                self.expr(&each.iter)?;
                self.scope(|this| {
                    this.declare(&each.pat)?;
                    this.labeled(&each.label, expr.id, |this| this.block(&each.body))
                })
            }
            ExprKind::Closure(closure) => self.closure(expr.id, closure),

            ExprKind::Path(Some(_), _)
            | ExprKind::Let(_, _, _, Recovered::Yes(_))
            | ExprKind::ConstBlock(_)
            | ExprKind::Move(..)
            | ExprKind::Gen(..)
            | ExprKind::Await(..)
            | ExprKind::Use(..)
            | ExprKind::TryBlock(..)
            | ExprKind::InlineAsm(_)
            | ExprKind::OffsetOf(..)
            | ExprKind::MacCall(_)
            | ExprKind::Yield(_)
            | ExprKind::Yeet(_)
            | ExprKind::UnsafeBinderCast(..)
            | ExprKind::DirectConstArg(_)
            | ExprKind::Err(_)
            | ExprKind::Dummy => Err(Unusual),
        }
    }

    fn exprs(&mut self, exprs: &'ast [Box<Expr>]) -> Result {
        exprs.iter().try_for_each(|expr| self.expr(expr))
    }

    fn optional<T>(
        &mut self,
        part: &'ast Option<Box<T>>,
        walk: impl FnOnce(&mut Self, &'ast T) -> Result,
    ) -> Result {
        part.as_deref().map_or(Ok(()), |part| walk(self, part))
    }

    fn arm(&mut self, arm: &'ast Arm) -> Result {
        self.scope(|this| {
            this.declare(&arm.pat)?;
            if let Some(guard) = &arm.guard {
                this.expr(&guard.cond)?;
            }
            this.optional(&arm.body, Self::expr)
        })
    }

    fn new_struct(&mut self, node: NodeId, new: &'ast StructExpr) -> Result {
        if new.qself.is_some() {
            return Err(Unusual);
        }
        self.path(node, &new.path, Place::Struct)?;
        new.fields.iter().try_for_each(|field| self.expr(&field.expr))?;
        match &new.rest {
            StructRest::Base(base) => self.expr(base),
            StructRest::Rest(_) | StructRest::None => Ok(()),
            StructRest::NoneWithError(_) => Err(Unusual),
        }
    }

    fn closure(&mut self, node: NodeId, closure: &'ast Closure) -> Result {
        if !matches!(closure.binder, ClosureBinder::NotPresent) || closure.coroutine_kind.is_some()
        {
            return Err(Unusual);
        }
        let parameters = &closure.fn_decl.inputs;
        let unreachable = mem::replace(&mut self.unreachable_labels, self.labels.len());
        self.scope(|this| {
            parameters.iter().try_for_each(|parameter| this.pattern(&parameter.pat))?;
            this.declare_all()?;
            let around = this.parameter_of.replace(node);
            parameters.iter().try_for_each(|parameter| this.ty(&parameter.ty))?;
            this.parameter_of = around;
            if let FnRetTy::Ty(ty) = &closure.fn_decl.output {
                this.ty(ty)?;
            }
            this.expr(&closure.body)
        })?;
        self.unreachable_labels = unreachable;
        Ok(())
    }

    /// Walks a loop or block with the label in front of it.
    fn labeled(
        &mut self,
        label: &'ast Option<Label>,
        target: NodeId,
        walk: impl FnOnce(&mut Self) -> Result,
    ) -> Result {
        let Some(label) = label else {
            return walk(self);
        };
        let name = self.name(label.ident);
        if self.reachable_label(name).is_some() {
            return Err(Unusual);
        }
        self.labels.push(KnownLabel { name, target, used: false });
        self.names.push((target, BodyName::Local(target)));
        walk(self)?;
        let is_used = self.labels.pop().is_some_and(|known| known.used);
        if is_used || label.ident.as_str().starts_with("'_") { Ok(()) } else { Err(Unusual) }
    }

    fn reachable_label(&mut self, name: Name) -> Option<&mut KnownLabel> {
        self.labels[self.unreachable_labels..].iter_mut().rev().find(|known| known.name == name)
    }

    fn jump(&mut self, node: NodeId, label: &'ast Option<Label>) -> Result {
        if let Some(label) = label {
            let name = self.name(label.ident);
            let known = self.reachable_label(name).ok_or(Unusual)?;
            known.used = true;
            let target = known.target;
            self.names.push((node, BodyName::Local(target)));
        }
        Ok(())
    }

    fn ty(&mut self, ty: &'ast Ty) -> Result {
        match &ty.kind {
            TyKind::Path(None, path) => self.path(ty.id, path, Place::Type),
            TyKind::Ref(lifetime, MutTy { ty: inner, .. }) => {
                match lifetime {
                    Some(lifetime) => self.lifetime(lifetime, LifetimeCtxt::Ref)?,
                    None => self.take(Taken::Reference(ty)),
                }
                self.ty(inner)
            }
            TyKind::Slice(inner) | TyKind::Paren(inner) | TyKind::Ptr(MutTy { ty: inner, .. }) => {
                self.ty(inner)
            }
            TyKind::Array(element, length) => {
                self.ty(element)?;
                self.length(length, IsRepeatExpr::No)
            }
            TyKind::Tup(types) => types.iter().try_for_each(|ty| self.ty(ty)),
            TyKind::Never | TyKind::Infer => Ok(()),
            _ => Err(Unusual),
        }
    }

    fn lifetime(&mut self, lifetime: &'ast Lifetime, context: LifetimeCtxt) -> Result {
        if !matches!(lifetime.ident.name, kw::StaticLifetime | kw::UnderscoreLifetime) {
            return Err(Unusual);
        }
        self.take(Taken::Lifetime(lifetime, context));
        Ok(())
    }

    fn generic_args(&mut self, segment: &'ast PathSegment) -> Result {
        match segment.args.as_deref() {
            None => Ok(()),
            Some(GenericArgs::AngleBracketed(given)) => {
                given.args.iter().try_for_each(|arg| match arg {
                    AngleBracketedArg::Arg(GenericArg::Type(ty)) => self.ty(ty),
                    AngleBracketedArg::Arg(GenericArg::Lifetime(lifetime)) => {
                        self.lifetime(lifetime, LifetimeCtxt::GenericArg)
                    }
                    AngleBracketedArg::Arg(GenericArg::Const(value)) => {
                        self.length(value, IsRepeatExpr::No)
                    }
                    AngleBracketedArg::Constraint(_) => Err(Unusual),
                })
            }
            Some(GenericArgs::Parenthesized(_) | GenericArgs::ParenthesizedElided(_)) => {
                Err(Unusual)
            }
        }
    }

    /// Walks a number that the types are told. It cannot name any variables.
    fn length(&mut self, length: &'ast AnonConst, repeats: IsRepeatExpr) -> Result {
        match &length.value.kind {
            ExprKind::Lit(_) => Ok(()),
            ExprKind::Path(None, path) if path.segments.iter().all(|name| name.args.is_none()) => {
                let name = self.name(path.segments[0].ident);
                if self.visible.contains_key(&name) {
                    return Err(Unusual);
                }
                self.recorded_by_itself(length.value.id, path);
                self.take(Taken::Length(length, repeats));
                Ok(())
            }
            _ => Err(Unusual),
        }
    }

    /// Walks a pattern and declares its variables.
    fn declare(&mut self, pat: &'ast Pat) -> Result {
        self.pattern(pat)?;
        self.declare_all()
    }

    /// Declares the variables that have been collected.
    fn declare_all(&mut self) -> Result {
        self.patterns += 1;
        let pattern = self.patterns;
        for Declared { ident, name, node, .. } in self.declared.drain(..) {
            let hidden = self.visible.insert(name, Variable { node, pattern });
            if hidden.is_some_and(|variable| variable.pattern == pattern) {
                return Err(Unusual);
            }
            self.hidden.push((name, hidden));
            self.names.push((node, BodyName::Local(node)));
            if self.first.insert((name, Role::Variable), node).is_none() {
                self.variables.push(ident);
            }
        }
        Ok(())
    }

    /// Walks a pattern, but only collects its variables: nothing in the pattern can name them.
    fn pattern(&mut self, pat: &'ast Pat) -> Result {
        match &pat.kind {
            PatKind::Wild | PatKind::Rest => Ok(()),
            PatKind::Ident(BindingMode::NONE, ident, None) if self.is_constant_name(ident.name) => {
                self.constant(pat.id, *ident);
                Ok(())
            }
            PatKind::Ident(mode, ident, inner) => {
                let name = self.name(*ident);
                self.declared.push(Declared { ident: *ident, name, mode: *mode, node: pat.id });
                self.optional(inner, Self::pattern)
            }
            PatKind::Path(None, path) => self.path(pat.id, path, Place::Pattern),
            PatKind::TupleStruct(None, path, fields) => {
                self.path(pat.id, path, Place::TupleStruct)?;
                self.patterns(fields)
            }
            PatKind::Struct(None, path, fields, PatFieldsRest::Rest(_) | PatFieldsRest::None) => {
                self.path(pat.id, path, Place::Struct)?;
                fields.iter().try_for_each(|field| self.pattern(&field.pat))
            }
            PatKind::Tuple(parts) | PatKind::Slice(parts) => self.patterns(parts),
            PatKind::Box(inner)
            | PatKind::Deref(inner)
            | PatKind::Paren(inner)
            | PatKind::Ref(inner, ..) => self.pattern(inner),
            PatKind::Expr(value) => self.expr(value),
            PatKind::Range(start, end, _) => {
                self.optional(start, Self::expr)?;
                self.optional(end, Self::expr)
            }
            PatKind::Or(choices) => self.choices(choices),
            PatKind::Path(Some(_), _)
            | PatKind::TupleStruct(Some(_), ..)
            | PatKind::Struct(..)
            | PatKind::Missing
            | PatKind::Never
            | PatKind::Guard(..)
            | PatKind::MacCall(_)
            | PatKind::Err(_) => Err(Unusual),
        }
    }

    fn patterns(&mut self, patterns: &'ast [Pat]) -> Result {
        patterns.iter().try_for_each(|pat| self.pattern(pat))
    }

    /// Walks the patterns of which one has to fit. Each of them declares the same variables, which
    /// are those of the first.
    fn choices(&mut self, choices: &'ast [Pat]) -> Result {
        let start = self.declared.len();
        let Some((first, others)) = choices.split_first() else {
            return Err(Unusual);
        };
        self.pattern(first)?;
        let end = self.declared.len();
        for other in others {
            let names = self.names.len();
            self.pattern(other)?;
            let (known, again) = self.declared[start..].split_at(end - start);
            if known.len() != again.len() {
                return Err(Unusual);
            }
            for variable in known {
                let same =
                    |again: &&Declared| again.name == variable.name && again.mode == variable.mode;
                let again = again.iter().find(same).ok_or(Unusual)?;
                // Choices inside of this one have taken that for the variable.
                for (_, name) in &mut self.names[names..] {
                    if *name == BodyName::Local(again.node) {
                        *name = BodyName::Local(variable.node);
                    }
                }
                self.names.push((again.node, BodyName::Local(variable.node)));
            }
            self.declared.truncate(end);
        }
        Ok(())
    }

    /// Whether a name that stands alone in a pattern is to be taken for a constant or variant. This
    /// goes by its first letter, and whoever resolves the names finds out if it is wrong.
    fn is_constant_name(&mut self, name: Symbol) -> bool {
        let begins_large = |name: &Symbol| name.as_str().starts_with(char::is_uppercase);
        *self.constant_names.entry(name).or_insert_with_key(begins_large)
    }

    fn path(&mut self, node: NodeId, path: &'ast Path, place: Place) -> Result {
        // Whoever uses one of these types is told each time that it is unstable.
        if matches!(path.segments[0].ident.name, sym::f16 | sym::f128) {
            return Err(Unusual);
        }
        if let [segment] = &path.segments[..] {
            self.single_name(node, path, segment, place)?;
        } else {
            self.several_names(node, path, place)?;
        }
        path.segments.iter().try_for_each(|segment| self.generic_args(segment))
    }

    fn single_name(
        &mut self,
        node: NodeId,
        path: &'ast Path,
        segment: &'ast PathSegment,
        place: Place,
    ) -> Result {
        let ident = segment.ident;
        let name = self.name(ident);
        if !matches!(place, Place::Type | Place::Struct)
            && let Some(variable) = self.visible.get(&name)
        {
            if place != Place::Expr || segment.args.is_some() {
                return Err(Unusual);
            }
            self.names.push((node, BodyName::Local(variable.node)));
            return Ok(());
        }

        let first = self.first_to_look_up(node, ident, Role::Path(place));
        if first == node {
            self.take(Taken::Path { node, path, place });
        } else if matches!(place, Place::Type | Place::Struct) {
            self.take(Taken::Again { first, path, place });
        }
        Ok(())
    }

    /// Looks up a path of several names. If somebody has written it, there may be something to say
    /// about each of them, so only those that come out of macros are looked up together.
    fn several_names(&mut self, node: NodeId, path: &'ast Path, place: Place) -> Result {
        // The last one may be something that a trait has.
        let last = path.segments.last().ok_or(Unusual)?;
        self.can_look_for_traits(last.ident)?;
        let is_from_macro = path.span.from_expansion()
            && path.segments.iter().all(|segment| segment.ident.span.from_expansion())
            && PrimTy::from_name(path.segments[0].ident.name).is_none();
        if is_from_macro {
            let names = |path: &'ast Path| {
                path.segments.iter().map(|segment| (segment.ident.name, segment.ident.span.ctxt()))
            };
            let mut hasher = FxHasher::default();
            names(path).for_each(|name| name.hash(&mut hasher));
            let first = *self.first_paths.entry(hasher.finish()).or_insert((node, path, place));
            let (first_node, first_path, first_place) = first;
            if first_node != node && first_place == place && names(first_path).eq(names(path)) {
                self.names.push((node, BodyName::Recorded(first_node)));
                let same = path.segments.iter().zip(&first_path.segments);
                self.names
                    .extend(same.map(|(name, first)| (name.id, BodyName::Recorded(first.id))));
                self.take(Taken::Again { first: first_node, path, place });
                return Ok(());
            }
        }
        self.recorded_by_itself(node, path);
        self.take(Taken::Path { node, path, place });
        Ok(())
    }

    /// Whatever this path means is recorded for its own nodes.
    fn recorded_by_itself(&mut self, node: NodeId, path: &'ast Path) {
        self.names.push((node, BodyName::Recorded(node)));
        if path.segments.len() > 1 {
            let names = path.segments.iter().map(|name| (name.id, BodyName::Recorded(name.id)));
            self.names.extend(names);
        }
    }

    fn constant(&mut self, node: NodeId, name: Ident) {
        if self.first_to_look_up(node, name, Role::Constant) == node {
            self.take(Taken::Constant { node, name });
        }
    }

    fn traits(&mut self, node: NodeId, name: Ident) -> Result {
        self.can_look_for_traits(name)?;
        if self.first_to_look_up(node, name, Role::Traits) == node {
            self.take(Taken::Traits { node, name });
        }
        Ok(())
    }

    /// Which traits are in scope for a name that is from elsewhere depends on the block that it
    /// stands in, and here it is only looked up once for the whole body.
    fn can_look_for_traits(&mut self, name: Ident) -> Result {
        if self.context(name).is_from_elsewhere { Err(Unusual) } else { Ok(()) }
    }

    /// The first node that has looked up this name for the same, which is this one if nobody has.
    /// The meaning of the name is recorded for that node.
    fn first_to_look_up(&mut self, node: NodeId, name: Ident, role: Role) -> NodeId {
        let name = Name(name.name, name.span.ctxt());
        let first = *self.first.entry((name, role)).or_insert(node);
        self.names.push((node, BodyName::Recorded(first)));
        first
    }

    fn take(&mut self, what: Taken<'ast>) {
        self.uses.push(Use { what, parameter_of: self.parameter_of });
    }

    fn name(&mut self, ident: Ident) -> Name {
        Name(ident.name, self.context(ident).of_variables)
    }

    fn context(&mut self, name: Ident) -> Context {
        let ctxt = name.span.ctxt();
        if ctxt.is_root() {
            return Context { of_variables: ctxt, is_from_elsewhere: false };
        }
        let context = match self.last_context {
            Some((last, context)) if last == ctxt => context,
            _ => Context {
                of_variables: ctxt.normalize_to_macro_rules(),
                is_from_elsewhere: !ctxt.normalize_to_macros_2_0().is_root(),
            },
        };
        self.last_context = Some((ctxt, context));
        context
    }
}
