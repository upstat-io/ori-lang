//! Implementation of the early lint pass.
//!
//! The early lint pass works on AST nodes after macro expansion and name
//! resolution, just before AST lowering. These lints are for purely
//! syntactical lints.

use rustc_ast::contents::Contents;
use rustc_ast::visit::{self as ast_visit, Visitor, walk_list};
use rustc_ast::{self as ast, AttrVec, HasAttrs};
use rustc_data_structures::fx::FxHashMap;
use rustc_errors::{BufferedEarlyLint, LintBuffer};
use rustc_feature::Features;
use rustc_middle::ty::RegisteredTools;
use rustc_session::lint::{Level, Lint, LintId};
use rustc_session::{Session, declare_lint_pass};
use rustc_span::{Ident, Span, Symbol};
use tracing::debug;

use crate::DiagAndSess;
use crate::context::{EarlyContext, LintContext, LintStore};
use crate::passes::EarlyLintPass;

pub(super) mod diagnostics;

macro_rules! lint_callback { ($cx:expr, $f:ident, $($args:expr),*) => ({
    $cx.pass.$f(&$cx.context, $($args),*);
}) }

/// Implements the AST traversal for early lint passes. `T` provides the
/// `check_*` methods.
struct EarlyContextAndPass<'ecx, T: EarlyLintPass> {
    context: EarlyContext<'ecx>,
    pass: T,
}

impl<'ecx, T: EarlyLintPass> EarlyContextAndPass<'ecx, T> {
    fn check_id(&mut self, id: ast::NodeId) {
        if self.context.buffered.map.is_empty() {
            return;
        }
        for early_lint in self.context.buffered.take(id) {
            let BufferedEarlyLint { span, node_id: _, lint_id, diagnostic } = early_lint;
            self.context.opt_span_lint(
                lint_id.lint,
                span,
                DiagAndSess { callback: diagnostic.0, sess: self.context.sess() },
            );
        }
    }

    /// Merge the lints specified by any lint attributes into the
    /// current lint context, call the provided function, then reset the
    /// lints in effect to their previous state.
    fn with_lint_attrs<F>(&mut self, id: ast::NodeId, attrs: &'_ [ast::Attribute], f: F)
    where
        F: FnOnce(&mut Self),
    {
        let is_crate_node = id == ast::CRATE_NODE_ID;
        debug!(?id);
        let push = self.context.builder.push(attrs, is_crate_node);

        debug!("early context: enter_attrs({:?})", attrs);
        lint_callback!(self, check_attributes, attrs);
        f(self);
        debug!("early context: exit_attrs({:?})", attrs);
        lint_callback!(self, check_attributes_post, attrs);
        self.context.builder.pop(push);
    }
}

impl<'ast, 'ecx, T: EarlyLintPass> ast_visit::Visitor<'ast> for EarlyContextAndPass<'ecx, T> {
    /// What the lints speak about, and the attributes that say how loud they are.
    const LOOKS_FOR: Contents = T::LOOKS_FOR.union(Contents::ATTRIBUTES);

    fn visit_id(&mut self, id: rustc_ast::NodeId) {
        self.check_id(id);
    }

    fn visit_param(&mut self, param: &'ast ast::Param) {
        self.with_lint_attrs(param.id, &param.attrs, |cx| {
            lint_callback!(cx, check_param, param);
            ast_visit::walk_param(cx, param);
        });
    }

    fn visit_item(&mut self, it: &'ast ast::Item) {
        self.with_lint_attrs(it.id, &it.attrs, |cx| {
            lint_callback!(cx, check_item, it);
            ast_visit::walk_item(cx, it);
            lint_callback!(cx, check_item_post, it);
        })
    }

    fn visit_foreign_item(&mut self, it: &'ast ast::ForeignItem) {
        self.with_lint_attrs(it.id, &it.attrs, |cx| {
            ast_visit::walk_item(cx, it);
        })
    }

    fn visit_pat(&mut self, p: &'ast ast::Pat) {
        lint_callback!(self, check_pat, p);
        ast_visit::walk_pat(self, p);
        lint_callback!(self, check_pat_post, p);
    }

    fn visit_pat_field(&mut self, field: &'ast ast::PatField) {
        self.with_lint_attrs(field.id, &field.attrs, |cx| {
            ast_visit::walk_pat_field(cx, field);
        });
    }

    fn visit_expr(&mut self, e: &'ast ast::Expr) {
        self.with_lint_attrs(e.id, &e.attrs, |cx| {
            lint_callback!(cx, check_expr, e);
            ast_visit::walk_expr(cx, e);
            lint_callback!(cx, check_expr_post, e);
        })
    }

    fn visit_expr_field(&mut self, f: &'ast ast::ExprField) {
        self.with_lint_attrs(f.id, &f.attrs, |cx| {
            ast_visit::walk_expr_field(cx, f);
        })
    }

    fn visit_stmt(&mut self, s: &'ast ast::Stmt) {
        // Add the statement's lint attributes to our
        // current state when checking the statement itself.
        // This allows us to handle attributes like
        // `#[allow(unused_doc_comments)]`, which apply to
        // sibling attributes on the same target
        //
        // Note that statements get their attributes from
        // the AST struct that they wrap (e.g. an item)
        self.with_lint_attrs(s.id, s.attrs(), |cx| {
            lint_callback!(cx, check_stmt, s);
            ast_visit::walk_stmt(cx, s);
        });
    }

    fn visit_fn(&mut self, fk: ast_visit::FnKind<'ast>, _: &AttrVec, span: Span, id: ast::NodeId) {
        lint_callback!(self, check_fn, fk, span, id);
        ast_visit::walk_fn(self, fk);
    }

    fn visit_field_def(&mut self, s: &'ast ast::FieldDef) {
        self.with_lint_attrs(s.id, &s.attrs, |cx| {
            ast_visit::walk_field_def(cx, s);
        })
    }

    fn visit_variant(&mut self, v: &'ast ast::Variant) {
        self.with_lint_attrs(v.id, &v.attrs, |cx| {
            lint_callback!(cx, check_variant, v);
            ast_visit::walk_variant(cx, v);
        })
    }

    fn visit_ty(&mut self, t: &'ast ast::Ty) {
        lint_callback!(self, check_ty, t);
        ast_visit::walk_ty(self, t);
    }

    fn visit_ident(&mut self, ident: &Ident) {
        lint_callback!(self, check_ident, ident);
    }

    fn visit_local(&mut self, l: &'ast ast::Local) {
        self.with_lint_attrs(l.id, &l.attrs, |cx| {
            lint_callback!(cx, check_local, l);
            ast_visit::walk_local(cx, l);
        })
    }

    fn visit_block(&mut self, b: &'ast ast::Block) {
        if b.contents.intersects(Self::LOOKS_FOR) {
            lint_callback!(self, check_block, b);
            ast_visit::walk_block(self, b);
        }
    }

    fn visit_arm(&mut self, a: &'ast ast::Arm) {
        self.with_lint_attrs(a.id, &a.attrs, |cx| {
            lint_callback!(cx, check_arm, a);
            ast_visit::walk_arm(cx, a);
        })
    }

    fn visit_generic_arg(&mut self, arg: &'ast ast::GenericArg) {
        lint_callback!(self, check_generic_arg, arg);
        ast_visit::walk_generic_arg(self, arg);
    }

    fn visit_generic_param(&mut self, param: &'ast ast::GenericParam) {
        self.with_lint_attrs(param.id, &param.attrs, |cx| {
            lint_callback!(cx, check_generic_param, param);
            ast_visit::walk_generic_param(cx, param);
        });
    }

    fn visit_generics(&mut self, g: &'ast ast::Generics) {
        lint_callback!(self, check_generics, g);
        ast_visit::walk_generics(self, g);
    }

    fn visit_where_predicate(&mut self, p: &'ast ast::WherePredicate) {
        lint_callback!(self, check_where_predicate, p);
        ast_visit::walk_where_predicate(self, p);
        lint_callback!(self, check_where_predicate_post, p);
    }

    fn visit_poly_trait_ref(&mut self, t: &'ast ast::PolyTraitRef) {
        lint_callback!(self, check_poly_trait_ref, t);
        ast_visit::walk_poly_trait_ref(self, t);
    }

    fn visit_assoc_item(&mut self, item: &'ast ast::AssocItem, ctxt: ast_visit::AssocCtxt) {
        self.with_lint_attrs(item.id, &item.attrs, |cx| {
            match ctxt {
                ast_visit::AssocCtxt::Trait => {
                    lint_callback!(cx, check_trait_item, item);
                }
                ast_visit::AssocCtxt::Impl { .. } => {
                    lint_callback!(cx, check_impl_item, item);
                }
            }
            ast_visit::walk_assoc_item(cx, item, ctxt);
            match ctxt {
                ast_visit::AssocCtxt::Trait => {
                    lint_callback!(cx, check_trait_item_post, item);
                }
                ast_visit::AssocCtxt::Impl { .. } => {
                    lint_callback!(cx, check_impl_item_post, item);
                }
            }
        });
    }

    fn visit_attribute(&mut self, attr: &'ast ast::Attribute) {
        lint_callback!(self, check_attribute, attr);
        ast_visit::walk_attribute(self, attr);
    }

    fn visit_macro_def(&mut self, mac: &'ast ast::MacroDef) {
        lint_callback!(self, check_mac_def, mac);
    }

    fn visit_mac_call(&mut self, mac: &'ast ast::MacCall) {
        lint_callback!(self, check_mac, mac);
        ast_visit::walk_mac(self, mac);
    }
}

/// Early lints work on different nodes - either on the crate root, or on freshly loaded modules.
/// This trait generalizes over those nodes.
pub enum EarlyCheckNode<'a> {
    CrateRoot(&'a ast::Crate, &'a [ast::Attribute]),
    LoadedMod(ast::NodeId, &'a [ast::Attribute], &'a [Box<ast::Item>]),
}

impl<'a> EarlyCheckNode<'a> {
    fn id(&self) -> ast::NodeId {
        match self {
            EarlyCheckNode::CrateRoot(_crate, _attrs) => ast::CRATE_NODE_ID,
            EarlyCheckNode::LoadedMod(id, _attrs, _items) => *id,
        }
    }
    fn attrs(&self) -> &'a [ast::Attribute] {
        match self {
            EarlyCheckNode::CrateRoot(_crate, attrs) => attrs,
            EarlyCheckNode::LoadedMod(_id, attrs, _items) => attrs,
        }
    }
    fn check<'ecx, T: EarlyLintPass>(&self, cx: &mut EarlyContextAndPass<'ecx, T>) {
        match self {
            EarlyCheckNode::CrateRoot(crate_, _attrs) => {
                lint_callback!(cx, check_crate, crate_);
                ast_visit::walk_crate(cx, crate_);
                lint_callback!(cx, check_crate_post, crate_);
            }
            EarlyCheckNode::LoadedMod(_id, attrs, items) => {
                walk_list!(cx, visit_attribute, *attrs);
                walk_list!(cx, visit_item, *items);
            }
        }
    }
}

declare_lint_pass!(
    /// Says nothing by itself, but goes to every node for which a lint was put aside.
    PutAside => []
);

impl EarlyLintPass for PutAside {}

/// Whether somebody asks for one of these lints, on the command line or in what has been read so
/// far.
fn is_asked_for(sess: &Session, lint_store: &LintStore, lints: &[LintId]) -> bool {
    let names = sess.psess.symbol_gallery.symbols.lock();
    lint_store.has_name(lints, |name| {
        sess.opts.lint_opts.iter().any(|(given, _)| given == name)
            || names.contains_key(&Symbol::intern(name))
    })
}

/// Drops the lints that were put aside although nobody is going to hear of them.
fn forget_silent(sess: &Session, lint_store: &LintStore, put_aside: &mut LintBuffer) {
    let mut are_heard = FxHashMap::default();
    let mut is_heard = |put_aside: &BufferedEarlyLint| {
        let id = put_aside.lint_id;
        *are_heard.entry(id).or_insert_with(|| {
            id.lint.default_level(sess.edition()) != Level::Allow
                || is_asked_for(sess, lint_store, &[id])
        })
    };
    put_aside.map.retain(|_, lints| {
        lints.retain(&mut is_heard);
        !lints.is_empty()
    });
}

/// Whether the lints that run before macros are expanded can say anything about what has been read
/// so far. Each of them is about names that a later edition uses as keywords, and silent unless
/// somebody asks for it.
pub fn has_lints_before_expansion(sess: &Session, lint_store: &LintStore) -> bool {
    let is_ahead = |lint: &&'static Lint| {
        let edition = lint.future_incompatible.and_then(|about| about.reason.edition());
        lint.default_level != Level::Allow || edition.is_none_or(|edition| sess.edition() < edition)
    };
    let lints: Vec<_> = crate::BuiltinCombinedPreExpansionLintPass::lint_vec()
        .into_iter()
        .filter(is_ahead)
        .map(LintId::of)
        .collect();
    is_asked_for(sess, lint_store, &lints)
}

pub fn check_ast_node<'a>(
    sess: &Session,
    features: &Features,
    pre_expansion: bool,
    lint_store: &LintStore,
    registered_lint_tools: &RegisteredTools,
    lint_buffer: Option<LintBuffer>,
    check_node: EarlyCheckNode<'a>,
) {
    let context = |lint_added_lints, put_aside| {
        EarlyContext::new(
            sess,
            features,
            lint_added_lints,
            lint_store,
            registered_lint_tools,
            put_aside,
        )
    };
    let mut put_aside = lint_buffer.unwrap_or_default();
    forget_silent(sess, lint_store, &mut put_aside);

    put_aside = if pre_expansion {
        let pass = crate::BuiltinCombinedPreExpansionLintPass::new();
        run_pass(&check_node, context(false, put_aside), pass)
    } else {
        let pass = crate::BuiltinCombinedEarlyLintPass::new();
        run_pass(&check_node, context(true, put_aside), pass)
    };
    // Whatever is left belongs to nodes inside of blocks that the lints have passed by.
    if !put_aside.map.is_empty() {
        put_aside = run_pass(&check_node, context(false, put_aside), PutAside);
    }

    // All of the buffered lints should have been emitted at this point.
    // If not, that means that we somehow buffered a lint for a node id
    // that was not lint-checked (perhaps it doesn't exist?). This is a bug.
    for (id, lints) in put_aside.map {
        if !lints.is_empty() {
            assert!(
                sess.dcx().has_errors().is_some(),
                "failed to process buffered lint here (dummy = {})",
                id == ast::DUMMY_NODE_ID
            );
            break;
        }
    }
}

/// Gives back the lints that were put aside for nodes at which `pass` has not been.
fn run_pass<T: EarlyLintPass>(
    check_node: &EarlyCheckNode<'_>,
    context: EarlyContext<'_>,
    pass: T,
) -> LintBuffer {
    let mut cx = EarlyContextAndPass { context, pass };
    cx.with_lint_attrs(check_node.id(), check_node.attrs(), |cx| check_node.check(cx));
    cx.context.buffered
}
