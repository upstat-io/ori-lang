//! Warns of what a function could do without, in the words of rustc's lints.

use ori_check::Needless;
use ori_graph::{EventKind, NONE};
use ori_lower::Lowered;
use rustc_data_structures::fx::{FxHashMap, FxHashSet};
use rustc_errors::{Applicability, Diag, DiagDecorator, SuggestionStyle};
use rustc_hir::def::{DefKind, Res};
use rustc_hir::intravisit::{self, Visitor};
use rustc_hir::{Expr, ExprKind, HirId, Node, QPath, find_attr};
use rustc_middle::ty::TyCtxt;
use rustc_session::lint::Lint;
use rustc_session::lint::builtin::{UNUSED_ASSIGNMENTS, UNUSED_MUT, UNUSED_VARIABLES};
use rustc_span::def_id::LocalDefId;
use rustc_span::{Span, Symbol};

/// Warns of everything needless that has been found in a function. Each comes with the number of its variable.
pub fn report(tcx: TyCtxt<'_>, body: LocalDefId, lowered: &Lowered<'_>, found: &[(u32, Needless)]) {
    if found.is_empty() {
        return;
    }
    let mut source = Source::default();
    source.visit_body(tcx.hir_body_owned_by(body));
    let around = tcx.local_parent(body);
    // Nobody has written the methods that come from a `derive`.
    let is_derived = matches!(tcx.def_kind(around), DefKind::Impl { of_trait: true })
        && find_attr!(tcx, around, AutomaticallyDerived);
    for (local, needless) in found {
        let id = lowered.variables[*local as usize];
        let (name, declared) = (tcx.hir_name(id), tcx.hir_span(id));
        let variable = Variable { tcx, lowered, source: &source, local: *local, id, name, declared };
        if declared.desugaring_kind().is_some() || (is_derived && *needless != Needless::Mut) {
            continue;
        }
        match *needless {
            Needless::Variable => variable.unused(found),
            // Those of a variable that nothing looks at are told together with it.
            Needless::Value { .. } if found.contains(&(*local, Needless::Variable)) => {}
            Needless::Value { given, next } => variable.unread(lowered.place(given), next.map(|it| lowered.place(it))),
            Needless::Argument => variable.unread_argument(),
            Needless::Mut => variable.unchanged(),
        }
    }
}

/// A variable of which something is needless.
struct Variable<'a, 'tcx> {
    tcx: TyCtxt<'tcx>,
    lowered: &'a Lowered<'a>,
    source: &'a Source,
    local: u32,
    id: HirId,
    name: Symbol,
    /// The whole pattern, with `mut`.
    declared: Span,
}

impl Variable<'_, '_> {
    /// Nothing looks at the variable. `found` holds everything needless in the function.
    fn unused(&self, found: &[(u32, Needless)]) {
        let given_at = match self.tcx.parent_hir_node(self.id) {
            Node::LetStmt(declaration) => declaration.init.map(|value| value.span),
            _ => Some(self.declared),
        };
        if given_at.is_some() && self.source.used.contains(&self.id) && !self.is_ever_set() {
            // Code uses it that comes behind its declaration, and the program never gets past that.
            return;
        }
        // Where a macro writes the declaration and gets the assignment from its caller, both are in the same place.
        let is_elsewhere = |span: &Span| {
            given_at.is_none_or(|given_at| {
                span.find_ancestor_inside(given_at).is_none()
                    && given_at.find_ancestor_in_same_ctxt(*span).is_none_or(|given_at| !given_at.contains(*span))
            })
        };
        let assigned: Vec<(Span, Option<Span>)> = found
            .iter()
            .filter_map(|(local, needless)| match *needless {
                Needless::Value { given, next } if *local == self.local => {
                    let next = next.map(|next| self.lowered.place(next));
                    Some((self.lowered.place(given), next.filter(is_elsewhere)))
                }
                _ => None,
            })
            .filter(|(given, _)| is_elsewhere(given))
            .collect();

        let name = self.name;
        if !assigned.is_empty() {
            let text = format!("variable `{name}` is assigned to, but never used");
            self.warn(UNUSED_VARIABLES, self.id, self.declared, text, |warning| {
                warning.note(format!("consider using `_{name}` instead"));
            });
            assigned.into_iter().for_each(|(given, next)| self.unread(given, next));
            return;
        }
        self.warn(UNUSED_VARIABLES, self.id, self.declared, format!("unused variable: `{name}`"), |warning| {
            if self.declared.from_expansion() {
                let text = format!("`{name}` is captured in macro and introduced a unused variable");
                warning.span_help(self.declared, text);
            } else {
                warning.multipart_suggestion_with_style(
                    "if this is intentional, prefix it with an underscore",
                    vec![(self.declared, format!("_{name}"))],
                    Applicability::MachineApplicable,
                    SuggestionStyle::ShowCode,
                );
            }
        });
    }

    fn is_ever_set(&self) -> bool {
        let graph = self.lowered.graph;
        let gives = |kind| matches!(kind, EventKind::Init | EventKind::Assign | EventKind::Update);
        graph.local_parameter[self.local as usize] != NONE
            || graph.events().any(|event| event.local == self.local && gives(event.kind))
    }

    /// Nothing looks at the value that the variable gets at a place. `next` is where it gets another one instead.
    fn unread(&self, given: Span, next: Option<Span>) {
        let name = self.name;
        // Code that is not an expression belongs to the declaration.
        let id = self.source.expressions.get(&given).copied().unwrap_or(self.id);
        let text = format!("value assigned to `{name}` is never read");
        self.warn(UNUSED_ASSIGNMENTS, id, given, text, |warning| match next {
            Some(next) => {
                warning.span_label(given, "this value is reassigned later and never used");
                let text = format!("`{name}` is overwritten here before the previous value is read");
                warning.span_label(next, text);
            }
            None => {
                warning.help("maybe it is overwritten before being read?");
            }
        });
    }

    /// Nothing looks at what the caller gives.
    fn unread_argument(&self) {
        let text = format!("value passed to `{}` is never read", self.name);
        self.warn(UNUSED_ASSIGNMENTS, self.id, self.declared, text, |warning| {
            warning.help("maybe it is overwritten before being read?");
        });
    }

    /// The variable is `mut` and never gets a second value.
    fn unchanged(&self) {
        let written = self.tcx.sess.source_map().span_until_non_whitespace(self.declared);
        let text = "variable does not need to be mutable".to_string();
        self.warn(UNUSED_MUT, self.id, self.declared, text, |warning| {
            warning.span_suggestion_short(written, "remove this `mut`", "", Applicability::MachineApplicable);
        });
    }

    /// Whether anybody wants to know is asked at the part of the source that has this id.
    fn warn(&self, lint: &'static Lint, id: HirId, at: Span, text: String, explain: impl FnOnce(&mut Diag<'_, ()>)) {
        let warning = DiagDecorator(|warning: &mut Diag<'_, ()>| {
            warning.primary_message(text);
            explain(warning);
        });
        self.tcx.emit_node_span_lint(lint, id, at, warning);
    }
}

/// What the source of a function says, whether the program ever gets there or not.
#[derive(Default)]
struct Source {
    /// Its expressions by their place, the outermost of each.
    expressions: FxHashMap<Span, HirId>,
    /// The variables that it uses.
    used: FxHashSet<HirId>,
}

impl<'tcx> Visitor<'tcx> for Source {
    fn visit_expr(&mut self, e: &'tcx Expr<'tcx>) {
        self.expressions.entry(e.span).or_insert(e.hir_id);
        match e.kind {
            ExprKind::Path(QPath::Resolved(None, path)) => {
                if let Res::Local(variable) = path.res {
                    self.used.insert(variable);
                }
            }
            // There the value of a missing `else` comes from.
            ExprKind::If(.., None) => _ = self.expressions.entry(e.span.shrink_to_hi()).or_insert(e.hir_id),
            _ => {}
        }
        intravisit::walk_expr(self, e);
    }
}
