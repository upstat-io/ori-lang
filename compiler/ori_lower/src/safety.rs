//! Finds operations that need `unsafe` and are outside of it, and `unsafe` blocks around nothing that needs them.
//!
//! Of all unsafe operations only calls are supported so far. The others are refused before anything is compiled.

use rustc_errors::codes::*;
use rustc_errors::{Applicability, Diag, DiagCtxtHandle, Diagnostic, EmissionGuarantee, Level};
use rustc_hir::intravisit::{self, Visitor};
use rustc_hir::{Block, BlockCheckMode, Expr, ExprKind, HeaderSafety, HirId, Node, Safety, UnsafeSource};
use rustc_middle::middle::codegen_fn_attrs::{TargetFeature, TargetFeatureKind};
use rustc_middle::ty::print::with_no_trimmed_paths;
use rustc_middle::ty::{self, Ty, TyCtxt, TypeckResults};
use rustc_session::lint::builtin::{UNSAFE_OP_IN_UNSAFE_FN, UNUSED_UNSAFE};
use rustc_span::def_id::{DefId, LocalDefId};
use rustc_span::{Span, Symbol};

/// Reports every call that is not allowed where it is, and warns of `unsafe` blocks that make no difference.
pub fn check_safety(tcx: TyCtxt<'_>, def: LocalDefId) {
    let id = tcx.local_def_id_to_hir_id(def);
    let context = match tcx.hir_fn_sig_by_hir_id(id).map(|signature| signature.header.safety) {
        Some(HeaderSafety::Normal(Safety::Unsafe)) => Context::UnsafeFunction,
        // A function with processor features of its own is unsafe to call for those who lack them. Inside of it, that
        // changes nothing.
        Some(HeaderSafety::Normal(Safety::Safe) | HeaderSafety::SafeTargetFeatures) | None => Context::Safe,
    };
    let mut check = Check {
        tcx,
        types: tcx.typeck(def),
        def,
        features: &tcx.body_codegen_attrs(def.to_def_id()).target_features,
        context,
        scope: id,
        needless: vec![],
        has_explained: false,
    };
    check.visit_expr(tcx.hir_body_owned_by(def).value);
    check.warn_of_needless();
}

/// What the code that is being looked at may do.
enum Context {
    Safe,
    /// In a function that is unsafe to call. That does not make what it does safe, but it is a lint and not an error.
    UnsafeFunction,
    /// In a block that a macro of the compiler has written.
    Allowed,
    UnsafeBlock {
        is_needed: bool,
        /// Those inside of it that would be needed if it were not there.
        inner: Vec<UnsafeBlock>,
    },
}

#[derive(Clone, Copy)]
struct UnsafeBlock {
    id: HirId,
    span: Span,
}

struct Check<'tcx> {
    tcx: TyCtxt<'tcx>,
    types: &'tcx TypeckResults<'tcx>,
    def: LocalDefId,
    /// The processor features that the function may use.
    features: &'tcx [TargetFeature],
    context: Context,
    /// The expression that is being looked at. Lints can be set for each one.
    scope: HirId,
    /// The `unsafe` blocks that could go, each with the one around it that already allows everything.
    needless: Vec<(UnsafeBlock, Option<Span>)>,
    /// Whether it has been said that an unsafe function needs `unsafe` inside.
    has_explained: bool,
}

impl<'tcx> Visitor<'tcx> for Check<'tcx> {
    fn visit_block(&mut self, block: &'tcx Block<'tcx>) {
        let context = match block.rules {
            BlockCheckMode::DefaultBlock => return intravisit::walk_block(self, block),
            BlockCheckMode::UnsafeBlock(UnsafeSource::CompilerGenerated) => Context::Allowed,
            BlockCheckMode::UnsafeBlock(UnsafeSource::UserProvided) => {
                let is_needed = self.tcx.lint_level_spec_at_node(UNUSED_UNSAFE, block.hir_id).is_allow();
                Context::UnsafeBlock { is_needed, inner: vec![] }
            }
        };
        let around = std::mem::replace(&mut self.context, context);
        intravisit::walk_block(self, block);
        let context = std::mem::replace(&mut self.context, around);
        if let Context::UnsafeBlock { is_needed, mut inner } = context {
            let this = UnsafeBlock { id: block.hir_id, span: block.span };
            if is_needed {
                self.needless.extend(inner.iter().map(|inner| (*inner, Some(this.span))));
                inner = vec![this];
            } else {
                self.needless.push((this, None));
            }
            if let Context::UnsafeBlock { inner: of_around, .. } = &mut self.context {
                of_around.extend(inner);
            }
        }
    }

    fn visit_expr(&mut self, e: &'tcx Expr<'tcx>) {
        let around = std::mem::replace(&mut self.scope, e.hir_id);
        let called = match e.kind {
            ExprKind::Call(called, _) if !self.types.is_method_call(e) => Some(self.types.expr_ty_adjusted(called)),
            ExprKind::MethodCall(..) => self.types.type_dependent_def_id(e.hir_id).map(|method| {
                self.tcx.type_of(method).instantiate(self.tcx, self.types.node_args(e.hir_id)).skip_norm_wip()
            }),
            _ => None,
        };
        if let Some(danger) = called.filter(|ty| ty.is_fn()).and_then(|ty| self.danger(ty)) {
            self.found(e.span, danger);
        }
        intravisit::walk_expr(self, e);
        self.scope = around;
    }
}

impl<'tcx> Check<'tcx> {
    /// What makes it unsafe to call a function of this type from here.
    fn danger(&self, ty: Ty<'tcx>) -> Option<Danger> {
        let is_unsafe = ty.fn_sig(self.tcx).safety().is_unsafe();
        let ty::FnDef(function, _) = *ty.kind() else {
            return is_unsafe.then_some(Danger::Unsafe(None));
        };
        let attributes = self.tcx.codegen_fn_attrs(function);
        if is_unsafe && !attributes.safe_target_features {
            return Some(Danger::Unsafe(Some(function)));
        }
        let features = &attributes.target_features;
        if self.tcx.is_target_feature_call_safe(features, self.features) {
            return None;
        }
        let is_missing = |feature: &&TargetFeature| {
            feature.kind == TargetFeatureKind::Enabled && self.features.iter().all(|has| has.name != feature.name)
        };
        let missing: Vec<Symbol> = features.iter().filter(is_missing).map(|feature| feature.name).collect();
        let in_build = self.tcx.sess.internal_target_features.iter().copied();
        let in_build = in_build.filter(|feature| missing.contains(feature)).collect();
        Some(Danger::Features { function, missing, in_build })
    }

    fn found(&mut self, span: Span, danger: Danger) {
        let tcx = self.tcx;
        let is_fine_in_functions = tcx.lint_level_spec_at_node(UNSAFE_OP_IN_UNSAFE_FN, self.scope).is_allow();
        match &mut self.context {
            Context::Allowed => {}
            Context::UnsafeBlock { is_needed, .. } => *is_needed = true,
            Context::UnsafeFunction => {
                // The body of a function that only hands its call on was not written by the program.
                if !is_fine_in_functions && tcx.hir_opt_delegation_sig_id(self.def).is_none() {
                    let body = tcx.hir_body_owned_by(self.def).value.span;
                    let explained = !std::mem::replace(&mut self.has_explained, true);
                    let explained = explained.then(|| (tcx.def_span(self.def), body));
                    let name = |id| with_no_trimmed_paths!(tcx.def_path_str(id));
                    let needs = "block";
                    let call = DangerousCall { span, danger: danger.map(name), needs, around: None, explained };
                    tcx.emit_node_span_lint(UNSAFE_OP_IN_UNSAFE_FN, self.scope, span, call);
                }
            }
            Context::Safe => {
                let needs = if is_fine_in_functions { "function or block" } else { "block" };
                let name = |id| tcx.def_path_str(id);
                let around = self.unsafe_item_around();
                tcx.dcx().emit_err(DangerousCall { span, danger: danger.map(name), needs, around, explained: None });
            }
        }
    }

    /// An unsafe function or block that this function is declared in. It does not count for what is inside.
    fn unsafe_item_around(&self) -> Option<Span> {
        let is_unsafe = |(id, node): &(HirId, Node<'_>)| match node {
            Node::Expr(Expr { kind: ExprKind::Block(block, _), .. }) => {
                matches!(block.rules, BlockCheckMode::UnsafeBlock(_))
            }
            _ => {
                let signature = self.tcx.hir_fn_sig_by_hir_id(*id);
                signature.is_some_and(|sig| matches!(sig.header.safety, HeaderSafety::Normal(Safety::Unsafe)))
            }
        };
        let (id, _) = self.tcx.hir_parent_iter(self.scope).find(is_unsafe)?;
        Some(self.tcx.sess.source_map().guess_head_span(self.tcx.hir_span(id)))
    }

    fn warn_of_needless(mut self) {
        let head = |span| self.tcx.sess.source_map().guess_head_span(span);
        self.needless.sort_by_key(|(block, _)| block.span);
        for (block, around) in self.needless {
            let (span, around) = (head(block.span), around.map(head));
            self.tcx.emit_node_span_lint(UNUSED_UNSAFE, block.id, span, NeedlessBlock { span, around });
        }
    }
}

/// What makes a call unsafe.
enum Danger<Function = DefId> {
    /// The function is declared `unsafe`. Only a pointer to a function has no name.
    Unsafe(Option<Function>),
    /// The function uses processor features that the caller may not have.
    Features {
        function: Function,
        missing: Vec<Symbol>,
        /// Those of the missing ones that the whole program is built for.
        in_build: Vec<Symbol>,
    },
}

impl Danger {
    fn map(self, name: impl Fn(DefId) -> String) -> Danger<String> {
        match self {
            Danger::Unsafe(function) => Danger::Unsafe(function.map(name)),
            Danger::Features { function, missing, in_build } => {
                Danger::Features { function: name(function), missing, in_build }
            }
        }
    }
}

struct DangerousCall {
    span: Span,
    danger: Danger<String>,
    /// What would have to be `unsafe`.
    needs: &'static str,
    /// Something unsafe around the function, which does not count.
    around: Option<Span>,
    /// The head and the body of the unsafe function around the call, if the message should say what to do about it.
    explained: Option<(Span, Span)>,
}

impl<'a, G: EmissionGuarantee> Diagnostic<'a, G> for DangerousCall {
    fn into_diag(self, dcx: DiagCtxtHandle<'a>, level: Level) -> Diag<'a, G> {
        let what = match &self.danger {
            Danger::Unsafe(Some(function)) => format!("unsafe function `{function}`"),
            Danger::Unsafe(None) => "unsafe function".to_string(),
            Danger::Features { function, .. } => format!("function `{function}` with `#[target_feature]`"),
        };
        let mut diag = Diag::new(dcx, level, format!("call to {what} is unsafe and requires unsafe {}", self.needs));
        diag.code(E0133);
        diag.span(self.span);
        match self.danger {
            Danger::Unsafe(_) => {
                diag.note("consult the function's documentation for information on how to avoid undefined behavior");
                diag.span_label(self.span, "call to unsafe function");
            }
            Danger::Features { missing, in_build, .. } => {
                diag.help(format!(
                    "in order for the call to be safe, the context requires the following additional target {}: {}",
                    if missing.len() == 1 { "feature" } else { "features" },
                    list(&missing),
                ));
                diag.span_label(self.span, "call to function with `#[target_feature]`");
                if !in_build.is_empty() {
                    let (features, them) = if in_build.len() == 1 { ("feature", "it") } else { ("features", "them") };
                    diag.note(format!(
                        "the {} target {features} being enabled in the build configuration does not remove the \
                         requirement to list {them} in `#[target_feature]`",
                        list(&in_build),
                    ));
                }
            }
        }
        if let Some(around) = self.around {
            diag.span_label(around, "items do not inherit unsafety from separate enclosing items");
        }
        if let Some((head, body)) = self.explained {
            diag.span_note(head, "an unsafe function restricts its caller, but its body is safe by default");
            diag.tool_only_multipart_suggestion(
                "consider wrapping the function body in an unsafe block",
                vec![(body.shrink_to_lo(), "{ unsafe ".into()), (body.shrink_to_hi(), "}".into())],
                Applicability::MachineApplicable,
            );
        }
        diag
    }
}

fn list(names: &[Symbol]) -> String {
    let names: Vec<&str> = names.iter().map(Symbol::as_str).collect();
    match names.as_slice() {
        [] => String::new(),
        [name] => name.to_string(),
        [one, other] => format!("{one} and {other}"),
        [others @ .., last] => format!("{}, and {last}", others.join(", ")),
    }
}

struct NeedlessBlock {
    span: Span,
    around: Option<Span>,
}

impl<'a, G: EmissionGuarantee> Diagnostic<'a, G> for NeedlessBlock {
    fn into_diag(self, dcx: DiagCtxtHandle<'a>, level: Level) -> Diag<'a, G> {
        let mut diag = Diag::new(dcx, level, "unnecessary `unsafe` block");
        diag.span_label(self.span, "unnecessary `unsafe` block");
        if let Some(around) = self.around {
            diag.span_label(around, "because it's nested under this `unsafe` block");
        }
        diag
    }
}
