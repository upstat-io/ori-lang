//! Explains how a variable can be without a value where it is read.

use std::ops::ControlFlow;

use rustc_errors::codes::*;
use rustc_errors::{Applicability, Diag};
use rustc_hir::intravisit::{self, Visitor};
use rustc_hir::{Expr, ExprKind, LetStmt, PatKind, Stmt, StmtKind};
use rustc_infer::infer::TyCtxtInferExt;
use rustc_middle::ty::{ParamEnv, TyCtxt, TypingMode};
use rustc_span::def_id::LocalDefId;
use rustc_span::{DesugaringKind, Span};
use rustc_trait_selection::error_reporting::InferCtxtErrorExt;

/// A variable that is read and has no value yet on some way there.
pub struct Unset<'a, 'tcx> {
    pub tcx: TyCtxt<'tcx>,
    pub body: LocalDefId,
    pub name: &'a str,
    pub used: Span,
    pub declared: Span,
    /// Everything in the function that gives the variable a value.
    pub assigned: Vec<Span>,
    /// Those of them that can have run before.
    pub earlier: Vec<Span>,
}

impl Unset<'_, '_> {
    pub fn report(self) {
        let Unset { tcx, body, name, used, declared, ref assigned, ref earlier } = self;
        let mut ways = Ways { name, assigned, found: vec![] };
        ways.visit_body(tcx.hir_body_owned_by(body));
        let mut ways = ways.found;

        // An assignment can contain the use, as `x += 1` does.
        let is_elsewhere = |span: &Span| !span.contains(used);
        // Where the choice comes behind the use, an assignment can only have run in an earlier round of a loop.
        let is_explained_later = ways.iter().any(|way| used < way.span && is_elsewhere(&way.span));
        let has_value_sometimes = earlier.iter().any(is_elsewhere) && !is_explained_later;
        let how = if has_value_sometimes {
            "is possibly-uninitialized"
        } else if earlier.is_empty() && assigned.iter().any(is_elsewhere) {
            "isn't initialized on any path leading to this point"
        } else {
            "isn't initialized"
        };
        let mut error = tcx.dcx().struct_span_err(used, format!("used binding `{name}` {how}"));
        error.code(E0381);
        error.span_label(used, format!("`{name}` used here but it {how}"));

        let is_before = |span: Span| span < used && !span.overlaps(used);
        ways.retain(|way| is_before(way.span));
        for way in &ways {
            error.span_label(way.span, way.text.clone());
        }
        if ways.is_empty() {
            for span in earlier.iter().filter(|span| is_before(**span)) {
                error.span_label(*span, "binding initialized here in some conditions");
            }
        }
        error.span_label(declared, "binding declared here but left uninitialized");
        if ways.iter().any(|way| way.is_condition) {
            error.note(
                "when checking initialization, the compiler describes possible control-flow paths without evaluating \
                 whether branch conditions can actually have the values shown",
            );
        }
        if !has_value_sometimes {
            self.suggest_value(&mut error);
        }
        error.emit();
    }

    fn suggest_value(&self, error: &mut Diag<'_>) {
        let found = Declaration(self.declared).visit_body(self.tcx.hir_body_owned_by(self.body));
        let Some(declaration) = found.break_value() else { return };
        let ty = self.tcx.typeck(self.body).node_type(declaration.pat.hir_id);
        let types = self.tcx.infer_ctxt().build(TypingMode::non_body_analysis());
        if let Some(value) = types.err_ctxt().ty_kind_suggestion(ParamEnv::empty(), ty) {
            let written = declaration.ty.map_or(declaration.pat.span, |ty| ty.span);
            error.span_suggestion_verbose(
                written.shrink_to_hi(),
                "consider assigning a value",
                format!(" = {value}"),
                Applicability::MaybeIncorrect,
            );
        }
    }
}

/// A choice in the program after which the variable can be without a value.
struct Way {
    span: Span,
    text: String,
    /// Whether the text says which value a condition has.
    is_condition: bool,
}

/// Finds the choices of which only one side gives the variable a value.
struct Ways<'a> {
    name: &'a str,
    assigned: &'a [Span],
    found: Vec<Way>,
}

impl Ways<'_> {
    fn condition(&mut self, span: Span, when: &str) {
        self.found.push(Way { span, text: format!("{when}, `{}` is not initialized", self.name), is_condition: true });
    }

    fn assigns(&self, side: &Expr<'_>) -> bool {
        Statements(self.assigned).visit_expr(side).is_break()
    }
}

impl<'tcx> Visitor<'tcx> for Ways<'_> {
    fn visit_expr(&mut self, e: &'tcx Expr<'tcx>) {
        if let ExprKind::If(condition, yes, no) = e.kind {
            match (self.assigns(yes), no.map(|no| (no, self.assigns(no)))) {
                (true, None) => {
                    self.condition(condition.span, "if this `if` condition is `false`");
                    self.found.push(Way {
                        span: e.span.shrink_to_hi(),
                        text: format!("an `else` arm might be missing here, initializing `{}`", self.name),
                        is_condition: false,
                    });
                }
                (true, Some((no, false))) if no.span.is_desugaring(DesugaringKind::WhileLoop) => {
                    self.condition(condition.span, "if this condition isn't met and the `while` loop runs 0 times");
                }
                (true, Some((no, false))) => {
                    let between = yes.span.shrink_to_hi().until(no.span);
                    self.condition(between, "if the `if` condition is `false` and this `else` arm is executed");
                }
                (false, Some((_, true))) => self.condition(condition.span, "if this condition is `true`"),
                (true, Some((_, true))) | (false, _) => {}
            }
        }
        intravisit::walk_expr(self, e);
    }
}

/// Looks for one of these assignments among the statements that always run with an expression.
struct Statements<'a>(&'a [Span]);

impl<'tcx> Visitor<'tcx> for Statements<'_> {
    type Result = ControlFlow<()>;

    fn visit_stmt(&mut self, statement: &'tcx Stmt<'tcx>) -> ControlFlow<()> {
        match statement.kind {
            StmtKind::Semi(e) if self.0.contains(&e.span) => ControlFlow::Break(()),
            _ => ControlFlow::Continue(()),
        }
    }
}

/// Finds the `let` without a value that declares the variable at this place.
struct Declaration(Span);

impl<'tcx> Visitor<'tcx> for Declaration {
    type Result = ControlFlow<&'tcx LetStmt<'tcx>>;

    fn visit_stmt(&mut self, statement: &'tcx Stmt<'tcx>) -> Self::Result {
        if let StmtKind::Let(declaration) = statement.kind
            && declaration.init.is_none()
            && let PatKind::Binding(..) = declaration.pat.kind
            && declaration.span.contains(self.0)
        {
            return ControlFlow::Break(declaration);
        }
        intravisit::walk_stmt(self, statement)
    }
}
