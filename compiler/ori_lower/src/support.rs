//! What this compiler can handle so far.
//!
//! This is the only place that decides it. Whatever [`crate::lower`] makes a graph of has passed here first as a whole, so
//! also the code in it that cannot run. The front end leaves some of what can be wrong in such code to later steps that
//! are not there yet, as with lifetimes, and code that needs them is refused wherever it stands.

use std::ops::ControlFlow;

use rustc_ast::LitKind;
use rustc_data_structures::fx::FxHashSet;
use rustc_hir::attrs::InlineAttr;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::intravisit::{self, Visitor};
use rustc_hir::{
    BindingMode, Body, BorrowKind, ByRef, ClosureKind, Expr, ExprKind, HirId, LetStmt, LoopSource, MatchSource, Pat,
    PatKind, UnOp, is_range_literal,
};
use rustc_middle::middle::codegen_fn_attrs::CodegenFnAttrFlags;
use rustc_middle::ty::adjustment::{Adjust, AutoBorrow, PointerCoercion};
use rustc_middle::ty::{
    self, BoundVarIndexKind, Instance, Region, RegionKind, Ty, TyCtxt, TypeSuperVisitable, TypeVisitable,
    TypeVisitableExt, TypeVisitor, TypeckResults,
};
use rustc_span::def_id::LocalDefId;
use rustc_span::hygiene::MacroKind;
use rustc_span::{ExpnKind, Span};
use rustc_target::spec::PanicStrategy;

use crate::assigned::Assigned;
use crate::bounds::{can_be_called, is_well_formed};
use crate::failure::failure;
use crate::types::{Callees, Function, NEVER_CALLED, function, generic, given_symbol, named, number, shape};

/// Names that the linker gives to marks of its own, whatever a program calls by them.
const MARKS: [&str; 3] = ["__bss_start", "_edata", "_end"];

/// Something in a program that this compiler cannot handle yet.
#[derive(Debug)]
pub struct Unsupported {
    pub span: Span,
    /// What it is called, as in "closures are not supported".
    pub what: String,
    /// What else there is to say about the place.
    pub label: Option<&'static str>,
    pub help: Option<&'static str>,
}

impl Unsupported {
    /// Of code that a macro of a library has written, the program only knows that macro.
    fn new(span: Span, what: String) -> Unsupported {
        let (span, what) = library_macro(span).unwrap_or((span, what));
        Unsupported { span, what, label: None, help: None }
    }
}

/// The macro of a library that has written the code at this place, as the program calls it, and where it does so.
fn library_macro(mut at: Span) -> Option<(Span, String)> {
    let mut outermost = None;
    while at.from_expansion() {
        let expansion = at.ctxt().outer_expn_data();
        if let ExpnKind::Macro(kind, name) = expansion.kind
            && expansion.macro_def_id.is_some_and(|id| !id.is_local())
        {
            let called = match kind {
                MacroKind::Bang => format!("`{name}!`"),
                MacroKind::Attr => format!("`#[{name}]`"),
                MacroKind::Derive => format!("`#[derive({name})]`"),
            };
            outermost = Some((expansion.call_site, called));
        }
        at = expansion.call_site;
    }
    outermost
}

/// A function in which everything is supported.
pub struct Supported<'tcx> {
    pub function: Function<'tcx>,
    pub body: &'tcx Body<'tcx>,
    pub types: &'tcx TypeckResults<'tcx>,
}

/// Looks through a body, and fails with everything in it that is not supported. Whatever the lowering has to know about
/// it beforehand is noted on the way. A body gives nothing back if no graph is made of it: the value of a constant that
/// the front end has computed, or something that belongs to the code around it.
pub fn look_through<'tcx>(
    tcx: TyCtxt<'tcx>,
    def: LocalDefId,
    callees: &mut Callees<'tcx>,
    assigned: &mut Assigned,
) -> Result<Option<Supported<'tcx>>, Vec<Unsupported>> {
    let span = tcx.def_span(def);
    let whole = |what: String| Err(vec![Unsupported::new(span, what)]);
    // The code around it is refused for using it.
    if tcx.is_typeck_child(def.to_def_id()) {
        return Ok(None);
    }
    match tcx.def_kind(def) {
        DefKind::Fn | DefKind::AssocFn => {}
        // The front end does not ask for each of them, and what is wrong with one is only found when it is computed.
        DefKind::AnonConst if tcx.trivial_const(def).is_some() => return Ok(None),
        DefKind::AnonConst => return whole("constants that have to be computed".into()),
        DefKind::Const { .. } | DefKind::AssocConst { .. } => return whole("constants".into()),
        DefKind::Static { .. } => return whole("statics".into()),
        DefKind::GlobalAsm => return whole("inline assembly".into()),
        kind => return whole(format!("bodies of the kind {kind:?}")),
    }
    if tcx.generics_of(def).requires_monomorphization(tcx) {
        return whole(generic(tcx, def.to_def_id()).into());
    }
    if !can_be_called(tcx, def.to_def_id()) {
        return whole(NEVER_CALLED.into());
    }
    if tcx.asyncness(def).is_async() {
        return whole("`async` functions".into());
    }
    if !tcx.opaque_types_defined_by(def).is_empty() {
        let is_result = tcx.fn_sig(def).skip_binder().output().skip_binder().has_opaque_types();
        return whole(
            if is_result { "`impl Trait` as a result" } else { "`impl Trait` in the alias of a type" }.into(),
        );
    }
    let attributes = tcx.codegen_fn_attrs(def);
    let special = [
        (attributes.link_section.is_some(), "`#[link_section]`"),
        (attributes.linkage.is_some(), "`#[linkage]`"),
        (attributes.alignment.is_some(), "functions with an alignment"),
        (attributes.flags.contains(CodegenFnAttrFlags::NAKED), "naked functions"),
        (attributes.patchable_function_entry.is_some(), "`#[patchable_function_entry]`"),
        (matches!(attributes.inline, InlineAttr::Force { .. }), "`#[rustc_force_inline]`"),
    ];
    if let Some((_, what)) = special.iter().find(|(is_there, _)| *is_there) {
        return whole(what.to_string());
    }
    let instance = Instance::mono(tcx, def.to_def_id());
    let function = match function(tcx, instance) {
        Ok(function) => function,
        Err(what) => return whole(what),
    };
    if attributes.contains_extern_indicator()
        && let Some(symbol) = given_symbol(tcx, instance).filter(|symbol| MARKS.contains(&symbol.as_str()))
    {
        return whole(format!("functions with the name `{symbol}`, which the linker uses itself,"));
    }
    let mut search = Search {
        tcx,
        types: tcx.typeck(def),
        callees,
        assigned,
        panics_speak: tcx.sess.panic_strategy() != PanicStrategy::ImmediateAbort,
        promises: without_lifetimes(&tcx.param_env(def)),
        never_used: None,
        called: None,
        refused: FxHashSet::default(),
        found: vec![],
        left_out: vec![],
        said_with: vec![],
        around: (span, 0),
    };
    let body = tcx.hir_body_owned_by(def);
    for parameter in body.params {
        search.pattern(parameter.pat, false);
    }
    search.visit_expr(body.value);
    for (id, written) in search.types.user_provided_types().items_in_stable_order() {
        let span = tcx.hir_span(HirId { owner: search.types.hir_owner, local_id: id });
        // Around it there may be something that was refused for the same reason.
        if let Err(what) = without_lifetimes(&written.value)
            && !search.found.iter().any(|found| found.span.contains(span))
            && !search.said_with.iter().any(|said| said.contains(span))
        {
            search.add(span, what);
        }
    }
    if search.found.is_empty() {
        // Nothing is supported because of a mistake about where something is said.
        search.found.extend(search.left_out.drain(..).next());
    }
    if search.found.is_empty() {
        Ok(Some(Supported { function, body, types: search.types }))
    } else {
        Err(search.found)
    }
}

/// Fails with what is not supported about something that is only good for some time. Nobody checks yet for how long that
/// is, nor whether it has been moved away.
fn without_lifetimes<'tcx>(it: &impl TypeVisitable<TyCtxt<'tcx>>) -> Result<(), String> {
    struct Search;

    impl<'tcx> TypeVisitor<TyCtxt<'tcx>> for Search {
        type Result = ControlFlow<&'static str>;

        fn visit_ty(&mut self, ty: Ty<'tcx>) -> Self::Result {
            match ty.kind() {
                ty::Ref(region, ..) if self.visit_region(*region).is_break() => ControlFlow::Break("references"),
                _ => ty.super_visit_with(self),
            }
        }

        fn visit_region(&mut self, region: Region<'tcx>) -> Self::Result {
            match region.kind() {
                // It was left to the front end to find one, and it can always take the longest.
                RegionKind::ReBound(BoundVarIndexKind::Canonical, _) => ControlFlow::Continue(()),
                _ => ControlFlow::Break("lifetimes"),
            }
        }
    }

    match it.visit_with(&mut Search) {
        ControlFlow::Continue(()) => Ok(()),
        ControlFlow::Break(what) => Err(what.into()),
    }
}

struct Search<'s, 'tcx> {
    tcx: TyCtxt<'tcx>,
    types: &'tcx TypeckResults<'tcx>,
    callees: &'s mut Callees<'tcx>,
    assigned: &'s mut Assigned,
    /// Whether a panic does more than to end the program.
    panics_speak: bool,
    /// Fails if something was promised about lifetimes to the function. That can decide which ones a call goes by, and
    /// what is called may ask for more of those.
    promises: Result<(), String>,
    /// The left side of an operator that never runs because its right side never comes.
    never_used: Option<HirId>,
    /// What the last call calls, and its arguments.
    called: Option<(HirId, &'tcx [Expr<'tcx>])>,
    /// The variables whose type is not supported, as was said where they got their value or where they were first used.
    refused: FxHashSet<HirId>,
    found: Vec<Unsupported>,
    /// What is not supported either, but was said at another place.
    left_out: Vec<Unsupported>,
    /// The places of types that were written for a variable of which it was said that it is not supported.
    said_with: Vec<Span>,
    /// The innermost code around that has a place in the source, and how much had been found before it.
    around: (Span, usize),
}

impl<'tcx> Visitor<'tcx> for Search<'_, 'tcx> {
    fn visit_expr(&mut self, e: &'tcx Expr<'tcx>) {
        let outside = self.around;
        if !e.span.is_dummy() {
            self.around = (e.span, self.found.len());
        }
        let goes_inside = match self.expression(e) {
            Ok(()) => true,
            Err(what) if self.is_said_elsewhere(e, &what) => {
                self.left_out.push(Unsupported::new(e.span, what));
                true
            }
            // What lies inside of it says nothing new.
            Err(what) => {
                self.add(e.span, what);
                self.note_variable(e);
                false
            }
        };
        if goes_inside {
            match e.kind {
                ExprKind::Binary(_, left, right) if !self.comes(right) => self.never_used = Some(left.hir_id),
                ExprKind::Call(called, arguments) => self.called = Some((called.hir_id, arguments)),
                _ => {}
            }
            self.assigned.enter(e);
            intravisit::walk_expr(self, e);
            self.assigned.leave(e);
        }
        if self.panics_speak
            && let Some(failure) = failure(self.tcx, self.types, e)
        {
            self.note(Unsupported {
                span: e.span,
                what: "panics".into(),
                label: Some(failure.description()),
                help: Some(
                    "with `-Z unstable-options -C panic=immediate-abort`, which need `RUSTC_BOOTSTRAP=1` in the \
                     environment, the program ends without a message instead",
                ),
            });
        }
        self.around = outside;
    }

    fn visit_local(&mut self, declared: &'tcx LetStmt<'tcx>) {
        if let Some(span) = declared.super_ {
            self.add(span, "`super let`".into());
        }
        if let Some(block) = declared.els {
            self.add(block.span, "`let` with `else`".into());
        }
        let said_before = self.found.len() + self.left_out.len();
        if let Some(value) = declared.init {
            self.visit_expr(value);
        }
        // A value that never comes says nothing about its type.
        let is_said = self.found.len() + self.left_out.len() > said_before
            && declared.init.is_some_and(|value| self.comes(value));
        let is_refused = self.pattern(declared.pat, is_said || declared.els.is_some());
        if let Some(written) = declared.ty.filter(|_| is_refused) {
            self.said_with.push(written.span);
        }
        if let Some(written) = declared.ty
            && let Some(ty) = self.types.node_type_opt(written.hir_id)
            && ty.is_raw_ptr()
            && without_lifetimes(&ty).is_ok()
            && !is_well_formed(self.tcx, ty)
        {
            self.add(written.span, "types with bounds that can never hold".into());
        }
    }
}

impl<'tcx> Search<'_, 'tcx> {
    fn add(&mut self, span: Span, what: String) {
        let new = Unsupported::new(span, what);
        // One macro can write several things that are missing.
        let is_known = |known: &Unsupported| known.span == new.span && known.what == new.what;
        if new.span == span || !self.found.iter().any(is_known) {
            self.note(new);
        }
    }

    /// Some macros write code without saying where it stands. It belongs to what is around it, and if something is
    /// missing there already, it says nothing new.
    fn note(&mut self, mut found: Unsupported) {
        if found.span.is_dummy() {
            let (place, found_before) = self.around;
            if self.found.len() > found_before {
                return;
            }
            found.span = place;
        }
        self.found.push(found);
    }

    /// Looks at the pattern of a parameter or of a variable, of which its value may have said already that it is not
    /// supported. Tells whether there is a variable in it whose type is not.
    fn pattern(&mut self, pattern: &Pat<'tcx>, is_said: bool) -> bool {
        let mode = || self.types.extract_binding_mode(self.tcx.sess, pattern.hir_id, pattern.span);
        let what = match pattern.kind {
            PatKind::Wild => None,
            PatKind::Binding(_, _, _, None) => match mode() {
                BindingMode(ByRef::No, _) => self.ty(self.types.node_type(pattern.hir_id)).err(),
                BindingMode(ByRef::Yes(..), _) => Some("references".into()),
            },
            _ => Some("patterns that are more than a name".into()),
        };
        if !is_said {
            let Some(what) = what else { return false };
            self.add(pattern.span, what);
        }
        let refused_before = self.refused.len();
        pattern.each_binding(|_, variable, _, _| {
            if self.refusal(self.types.node_type(variable)).is_some() {
                self.refused.insert(variable);
            }
        });
        self.refused.len() > refused_before
    }

    /// Notes that something was said about a variable where it is used, if that is due to its type. So it is with a
    /// parameter: as long as it is not used, there is nothing to say about it.
    fn note_variable(&mut self, used: &Expr<'tcx>) {
        if let ExprKind::Path(ref path) = used.kind
            && let Res::Local(variable) = self.types.qpath_res(path, used.hir_id)
            && self.refusal(self.types.node_type(variable)).is_some()
        {
            self.refused.insert(variable);
        }
    }

    /// Whether it is said at another place what is not supported about an expression: where a variable got its value or
    /// was first used, or at one of the values that the expression is made of.
    fn is_said_elsewhere(&mut self, e: &Expr<'tcx>, what: &str) -> bool {
        if let Some((called, arguments)) = self.called
            && called == e.hir_id
            && arguments.iter().any(|argument| self.says(argument, what))
        {
            return true;
        }
        match e.kind {
            ExprKind::Path(ref path) => {
                let variable = self.types.qpath_res(path, e.hir_id);
                matches!(variable, Res::Local(variable) if self.refused.contains(&variable))
            }
            // Whatever is taken out of a value depends on what that is.
            ExprKind::Field(of, _) | ExprKind::Index(of, ..) | ExprKind::Unary(UnOp::Deref, of) => self.is_refused(of),
            ExprKind::Call(called, _) if named(self.tcx, self.types.expr_ty(called)).is_none() => {
                self.is_refused(called)
            }
            ExprKind::Call(_, values) => values.iter().any(|value| self.says(value, what)),
            ExprKind::MethodCall(_, of, values, _) => {
                self.says(of, what) || values.iter().any(|value| self.says(value, what))
            }
            ExprKind::Binary(_, one, other) | ExprKind::If(_, one, Some(other)) => {
                self.says(one, what) || self.says(other, what)
            }
            ExprKind::Unary(_, of) | ExprKind::Cast(of, _) | ExprKind::Type(of, _) | ExprKind::DropTemps(of) => {
                self.says(of, what)
            }
            ExprKind::Block(block, _) => block.expr.is_some_and(|value| self.says(value, what)),
            _ => false,
        }
    }

    /// Whether this is said about the value of an expression where that stands.
    fn says(&mut self, e: &Expr<'tcx>, what: &str) -> bool {
        let types = [self.types.expr_ty(e), self.types.expr_ty_adjusted(e)];
        self.comes(e) && types.into_iter().any(|ty| self.refusal(ty).is_some_and(|said| said == what))
    }

    /// Whether anything is said about the value of an expression because of its type.
    fn is_refused(&mut self, e: &Expr<'tcx>) -> bool {
        self.comes(e) && self.refusal(self.types.expr_ty(e)).is_some()
    }

    /// What is not supported about a value of this type.
    fn refusal(&mut self, ty: Ty<'tcx>) -> Option<String> {
        self.ty(ty).and_then(|()| if named(self.tcx, ty).is_none() { without_lifetimes(&ty) } else { Ok(()) }).err()
    }

    fn ty(&mut self, ty: Ty<'tcx>) -> Result<(), String> {
        match named(self.tcx, ty) {
            Some((id, args)) => self.callees.find(self.tcx, id, args).map(|_| ()),
            None => shape(self.tcx, ty).map(|_| ()),
        }
    }

    /// Whether an expression ever has a value. Whatever is done with one that never comes is never done.
    fn comes(&self, e: &Expr<'tcx>) -> bool {
        !self.types.expr_ty(e).is_never()
    }

    /// Looks at an expression by itself, without those inside of it.
    fn expression(&mut self, e: &Expr<'tcx>) -> Result<(), String> {
        if let Some(name) = self.construct(e) {
            return Err(name);
        }
        let own = self.types.expr_ty(e);
        let is_used = !own.is_never() && self.never_used != Some(e.hir_id);
        for adjustment in self.types.expr_adjustments(e).iter().filter(|_| is_used) {
            let what = match adjustment.kind {
                Adjust::NeverToAny => continue,
                Adjust::Pointer(change) => match change {
                    PointerCoercion::ReifyFnPointer(_)
                    | PointerCoercion::UnsafeFnPointer
                    | PointerCoercion::ClosureFnPointer(_) => "function pointers",
                    PointerCoercion::MutToConstPointer | PointerCoercion::ArrayToPointer => "raw pointers",
                    PointerCoercion::Unsize => "conversions to types without a fixed size",
                },
                Adjust::Borrow(AutoBorrow::RawPtr(_)) => "raw pointers",
                Adjust::Deref(_) | Adjust::Borrow(_) | Adjust::GenericReborrow(_) => "references",
            };
            return Err(what.into());
        }
        // About numbers there is nothing more to ask.
        if number(self.tcx, own).is_none() {
            self.ty(own)?;
            let is_free = without_lifetimes(&own);
            if named(self.tcx, own).is_none() {
                is_free?;
            } else if is_free.is_err() {
                self.promises.clone()?;
            }
        }
        match e.kind {
            ExprKind::MethodCall(..) => {
                let method = self.types.type_dependent_def_id(e.hir_id).expect("a method call has a method");
                let args = self.types.node_args(e.hir_id);
                self.callees.find(self.tcx, method, args)?;
                if without_lifetimes(&args).is_err() {
                    self.promises.clone()?;
                }
            }
            ExprKind::Call(called, _) => {
                let called = self.types.expr_ty(called);
                if self.types.is_method_call(e) || named(self.tcx, called).is_none() {
                    return Err(match called.kind() {
                        ty::Closure(..) => "closures".into(),
                        _ => format!("calling a value of type `{called}`"),
                    });
                }
            }
            ExprKind::Binary(.., right) if !self.comes(right) => {}
            ExprKind::Binary(_, operand, _) | ExprKind::AssignOp(_, operand, _) | ExprKind::Unary(_, operand) => {
                let of = self.types.expr_ty(operand);
                let is_missing = self.types.is_method_call(e) || number(self.tcx, of).is_none();
                if is_missing && self.is_first_to_say(of) {
                    return Err(format!("this operator on values of type `{of}`"));
                }
            }
            ExprKind::Cast(from, _) => {
                let from = self.types.expr_ty(from);
                let is_missing = [from, own].iter().any(|ty| number(self.tcx, *ty).is_none());
                if is_missing && from != own && self.is_first_to_say(from) {
                    return Err(format!("casting `{from}` to `{own}`"));
                }
            }
            ExprKind::Path(ref path) => match self.types.qpath_res(path, e.hir_id) {
                Res::Local(_) | Res::Def(DefKind::Fn | DefKind::AssocFn, _) => {}
                Res::Def(DefKind::Const { .. } | DefKind::AssocConst { .. }, _) => return Err("constants".into()),
                Res::Def(DefKind::Static { .. }, _) => return Err("statics".into()),
                _ => return Err("this name".into()),
            },
            _ => {}
        }
        Ok(())
    }

    /// Whether what is done with a value of this type is the first thing to say about it. The value may never come, and
    /// if already its type is not supported, then there is more to say about where it comes from.
    fn is_first_to_say(&mut self, ty: Ty<'tcx>) -> bool {
        !ty.is_never() && self.ty(ty).is_ok()
    }

    /// What an expression is called, if none of its kind is supported.
    fn construct(&self, e: &Expr<'tcx>) -> Option<String> {
        if is_range_literal(e) {
            return Some("ranges".into());
        }
        let name = match e.kind {
            ExprKind::Call(..)
            | ExprKind::MethodCall(..)
            | ExprKind::Binary(..)
            | ExprKind::Unary(UnOp::Not | UnOp::Neg, _)
            | ExprKind::Cast(..)
            | ExprKind::Type(..)
            | ExprKind::DropTemps(_)
            | ExprKind::If(..)
            | ExprKind::Loop(_, _, LoopSource::Loop | LoopSource::While, _)
            | ExprKind::Block(..)
            | ExprKind::Assign(..)
            | ExprKind::AssignOp(..)
            | ExprKind::Path(_)
            | ExprKind::Break(..)
            | ExprKind::Continue(_)
            | ExprKind::Ret(_)
            | ExprKind::Tup([])
            | ExprKind::Err(_) => return None,
            ExprKind::Lit(literal) => match literal.node {
                LitKind::Int(..) | LitKind::Byte(_) | LitKind::Char(_) | LitKind::Bool(_) | LitKind::Err(_) => {
                    return None;
                }
                LitKind::Float(..) => "floating-point numbers",
                LitKind::Str(..) | LitKind::ByteStr(..) | LitKind::CStr(..) => "strings",
            },
            ExprKind::Match(_, _, source) => match source {
                MatchSource::Normal | MatchSource::Postfix => "`match`",
                MatchSource::ForLoopDesugar => "`for` loops",
                MatchSource::TryDesugar(_) => "the operator `?`",
                MatchSource::AwaitDesugar => "`.await`",
                MatchSource::FormatArgs => "`format_args!`",
            },
            ExprKind::Loop(_, _, LoopSource::ForLoop, _) => "`for` loops",
            ExprKind::Let(_) => "`let` in a condition",
            ExprKind::Unary(UnOp::Deref, pointer) => match self.types.expr_ty_adjusted(pointer).kind() {
                ty::RawPtr(..) => "raw pointers",
                ty::Ref(..) => "references",
                _ => return Some(format!("this operator on values of type `{}`", self.types.expr_ty(pointer))),
            },
            ExprKind::AddrOf(BorrowKind::Raw, ..) => "raw pointers",
            ExprKind::AddrOf(BorrowKind::Ref | BorrowKind::Pin, ..) => "references",
            ExprKind::Tup(_) => "tuples",
            ExprKind::Array(_) | ExprKind::Repeat(..) => "arrays",
            ExprKind::Struct(..) => with_fields(self.types.expr_ty(e)),
            ExprKind::Field(of, _) => with_fields(self.types.expr_ty_adjusted(of)),
            ExprKind::Index(..) => "indexing",
            ExprKind::Closure(closure) => match closure.kind {
                ClosureKind::Closure => "closures",
                ClosureKind::Coroutine(kind) => return Some(kind.to_plural_string()),
                ClosureKind::CoroutineClosure(kind) => return Some(format!("{kind:#}closures")),
            },
            ExprKind::ConstBlock(block) => match self.tcx.hir_body(block.body).value.peel_blocks().kind {
                // The macro of this name writes such a block.
                ExprKind::OffsetOf(..) => "`offset_of!`",
                _ => "`const` blocks",
            },
            ExprKind::Use(..) => "`.use`",
            ExprKind::Become(_) => "`become`",
            ExprKind::Yield(..) => "`yield`",
            ExprKind::InlineAsm(_) => "inline assembly",
            ExprKind::OffsetOf(..) => "`offset_of!`",
            ExprKind::UnsafeBinderCast(..) => "unsafe binders",
        };
        Some(name.into())
    }
}

/// What the types are called that have fields as this one has.
fn with_fields(ty: Ty<'_>) -> &'static str {
    match ty.kind() {
        ty::Tuple(_) => "tuples",
        ty::Adt(definition, _) if definition.is_union() => "unions",
        ty::Adt(definition, _) if definition.is_enum() => "enums",
        _ => "structs",
    }
}
