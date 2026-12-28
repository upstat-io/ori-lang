//! Taking a new version of a function into a crate that has been compiled already.
//!
//! The query for the names of a crate makes a resolver, uses it and drops it. Here it stays, so
//! that a function can come later. What the front end does with a whole crate before it looks at
//! types is then done with that one function: reading it, expansion, the checks and lints on the
//! syntax tree, resolving its names and lowering. The same functions do it. They are given a crate
//! that has the attributes and the modules around the function, and nothing else.
//!
//! The new version is a definition of its own beside the old one. What is known about a definition
//! never changes, so nothing that has been worked out has to be thrown away.

use std::mem;

use rustc_ast::visit::{self, Visitor};
use rustc_ast::{self as ast, AttrVec, ItemKind, ModKind};
use rustc_ast_lowering::lower_late_item;
use rustc_data_structures::fx::FxHashSet;
use rustc_data_structures::sync::WorkerLocal;
use rustc_expand::base::ExtCtxt;
use rustc_expand::expand::AstFragment;
use rustc_hir::def::DefKind;
use rustc_hir::def_id::{DefIndex, LOCAL_CRATE, LocalDefId, LocalDefIdMap, LocalModId};
use rustc_hir::{CRATE_OWNER_ID, OwnerId};
use rustc_lint::{EarlyCheckNode, unerased_lint_store};
use rustc_middle::ty::{ResolverAstLowering, TyCtxt};
use rustc_parse::lexer::StripTokens;
use rustc_parse::parser::{AllowConstBlockItems, ForceCollect};
use rustc_parse::{new_parser_from_source_str, unwrap_or_emit_fatal};
use rustc_resolve::{Resolver, ResolverArenas};
use rustc_session::Session;
use rustc_session::lint::builtin::*;
use rustc_session::lint::{Lint, LintId};
use rustc_span::{BytePos, FileName, Pos, Span, Symbol, sym};
use smallvec::smallvec;
use thin_vec::{ThinVec, thin_vec};

use crate::passes;

/// Where a resolver puts what it finds.
pub type Arenas<'ra> = WorkerLocal<ResolverArenas<'ra>>;

pub fn arenas<'ra>() -> Arenas<'ra> {
    WorkerLocal::new(|_| Resolver::arenas())
}

/// The names of a crate, and what is needed to resolve more of them later.
pub struct Names<'ra, 'tcx> {
    resolver: Resolver<'ra, 'tcx>,
    outline: Outline,
    expects_unused: bool,
    /// The functions that are more than a body behind a signature, whether somebody has written
    /// that or a macro has. They stay as they are.
    fixed: FxHashSet<LocalDefId>,
}

/// The lints that find what nobody uses. Whether they find anything in one place depends on what is
/// used in all others. A lint is known by its address, and only the static that declares it has the
/// right one.
static ABOUT_USES: [&&Lint; 7] = [
    &DEAD_CODE,
    &DEAD_CODE_PUB_IN_BINARY,
    &REDUNDANT_IMPORTS,
    &UNUSED_EXTERN_CRATES,
    &UNUSED_IMPORTS,
    &UNUSED_MACROS,
    &UNUSED_MACRO_RULES,
];

/// The attributes that say something about nothing but the function that they stand at, or about a
/// part of it. A new version has them as well.
static ABOUT_ITSELF: [Symbol; 13] = [
    sym::allow,
    sym::cfg,
    sym::cfg_attr,
    sym::cold,
    sym::deny,
    sym::deprecated,
    sym::doc,
    sym::export_name,
    sym::forbid,
    sym::inline,
    sym::must_use,
    sym::no_mangle,
    sym::warn,
];

/// A new version of a function.
#[derive(Clone, Copy, Debug)]
pub struct Version {
    pub function: LocalDefId,
    /// A module with nothing but the function in it, for what is checked module by module. The
    /// function's parent is the module that the old version is in.
    pub module: LocalModId,
}

impl<'ra, 'tcx> Names<'ra, 'tcx> {
    /// Expands the crate and resolves its names, as the query for them does, and answers the query.
    /// Nobody may have asked it before.
    pub fn of(tcx: TyCtxt<'tcx>, arenas: &'ra Arenas<'ra>) -> Self {
        let (mut resolver, krate) = passes::resolve(tcx, arenas, |resolver| resolver.note_users());
        let outputs = resolver.outputs_so_far();
        let outline = Outline::of(&krate, &outputs.ast_lowering);
        tcx.feed_unit_query().resolver_for_lowering_raw(passes::for_lowering(tcx, krate, outputs));
        Names { resolver, outline, expects_unused: false, fixed: FxHashSet::default() }
    }

    /// Gets ready for new versions of functions, once everything else about the crate has been
    /// done. Tells whether there can be any. A crate that the front end has something to say about
    /// needs all of its messages again. And nobody can tell from one function whether a feature is
    /// still used, or whether two identifiers look alike.
    pub fn prepare(&mut self) -> bool {
        let tcx = self.resolver.tcx();
        let is_possible = tcx.dcx().is_silent()
            && tcx.features().enabled_features().is_empty()
            && are_ascii(tcx.sess)
            && self.heed_expectations();
        if is_possible {
            self.heed_contents();
        }
        is_possible
    }

    /// Whether there can be a new version of a function, as far as that depends on what the one
    /// that is there consists of.
    pub fn can_change(&self, function: LocalDefId) -> bool {
        !self.fixed.contains(&function) && !self.resolver.is_bound(function)
    }

    /// Whether the crate expects something not to be used. Then a new version of a function must
    /// not be the first to use it.
    pub fn expects_unused(&self) -> bool {
        self.expects_unused
    }

    /// Makes sure that every lint that the crate expects is found again. In a function that stays
    /// as it is, it is. But everything in a module can be what an expectation about the module
    /// needs, so there the functions stay as they are. Tells whether there are others.
    fn heed_expectations(&mut self) -> bool {
        let tcx = self.resolver.tcx();
        for (id, _) in tcx.lint_expectations(()) {
            let owner = id.hir_id.owner;
            if owner == CRATE_OWNER_ID {
                return false;
            }
            self.fixed.insert(owner.def_id);
            self.outline.modules.remove(&owner.def_id);
            let levels = tcx.shallow_lint_levels_on(owner).specs.get(&id.hir_id.local_id);
            let expected = levels.into_iter().flatten().filter(|(_, it)| it.lint_id() == Some(*id));
            self.expects_unused |= expected.into_iter().any(|(lint, _)| {
                ABOUT_USES.iter().any(|about_uses| *lint == LintId::of(about_uses))
            });
        }
        true
    }

    /// Looks for functions with others inside, or with closures, types or constants of their own.
    fn heed_contents(&mut self) {
        let tcx = self.resolver.tcx();
        // More definitions will come, so they must not be asked for as if these were all.
        let count = tcx.definitions_untracked().num_definitions();
        for index in 0..count {
            let definition = LocalDefId { local_def_index: DefIndex::from_usize(index) };
            // Lifetimes without a name are definitions as well.
            if tcx.def_kind(definition) != DefKind::LifetimeParam {
                self.fixed.extend(tcx.opt_local_parent(definition));
            }
        }
    }

    /// The places in the crate whose line or column the program itself tells. If one of them moves,
    /// then code changes that is still the same.
    pub fn told_places(&self) -> impl Iterator<Item = Span> {
        self.resolver.told_places()
    }

    /// Where the text of a function begins if it has attributes, which its item does not tell.
    pub fn first_attribute(&self, function: LocalDefId) -> Option<BytePos> {
        self.outline.first_attributes.get(&function).copied()
    }

    /// Whether `text` is that of a function that stands for itself. No other one can be replaced.
    /// `name` is not the name of anything read before.
    pub fn stands_alone(&self, name: FileName, text: String) -> bool {
        read(self.resolver.tcx().sess, name, text).is_some()
    }

    /// Takes in a new version of `function`, which is the first one that there was. `text` holds
    /// the new one with its attributes and nothing else, and `name` is not the name of anything
    /// read before. The definition exists from then on, and everything can be asked about it.
    /// Nothing comes back if the new version does not stand for itself, or if something is wrong
    /// with its names. What is wrong otherwise is reported.
    pub fn take_in(
        &mut self,
        function: LocalDefId,
        name: FileName,
        text: String,
    ) -> Option<Version> {
        let tcx = self.resolver.tcx();
        let module = tcx.parent_module_from_def_id(function);
        let sess = tcx.sess;
        let features = tcx.features();
        let lint_store = unerased_lint_store(sess);

        // Everything in there belongs to code that has been checked.
        sess.psess.gated_spans.spans.borrow_mut().clear();
        let version = read(sess, name, text)?;
        let (ident, span) = (version.kind.ident()?, version.span);

        let (mut krate, depth) = self.outline.around(module, version)?;
        passes::pre_expansion_lint(
            sess,
            features,
            lint_store,
            tcx.registered_lint_tools(()),
            EarlyCheckNode::CrateRoot(&krate, &krate.attrs),
            tcx.crate_name(LOCAL_CRATE),
        );

        let version = innermost(&mut krate, depth).pop()?;
        self.resolver.enter(module, function);
        let lints = passes::LintStoreExpandImpl(lint_store);
        let config = passes::expansion_config(tcx, tcx.recursion_limit());
        let mut context = ExtCtxt::new(sess, config, &mut self.resolver, Some(&lints));
        let fragment = AstFragment::Items(smallvec![version]);
        let expanded = context.monotonic_expander().fully_expand_fragment(fragment).make_items();
        let mut found = mem::take(&mut context.buffered_early_lint);
        sess.psess.buffered_lints.with_lock(|buffered| buffered.append(&mut found));
        // Only now it can be seen what the macros have made of it.
        let [version] = &expanded[..] else { return None };
        if !is_plain(version) {
            return None;
        }
        innermost(&mut krate, depth).extend(expanded);

        rustc_ast_passes::ast_validation::check_crate(
            sess,
            features,
            &krate,
            tcx.is_sdylib_interface_build(),
            self.resolver.lint_buffer(),
        );
        let version = innermost(&mut krate, depth).last()?.clone();
        let id = version.id;
        if !self.resolver.resolve_in(module, &krate, &version) {
            return None;
        }

        let around = self.resolver.define_module(module, ident.name, span);
        let lowering = self.resolver.lowering_of(id);
        passes::check_early(tcx, &krate, lowering.lint_buffer.steal());

        let version = innermost(&mut krate, depth).pop()?;
        let around = module_with(around, ident, span, version);
        let ItemKind::Mod(_, _, ModKind::Loaded(items, ..)) = &around.kind else { return None };
        let lower = |item: &ast::Item| {
            let def_id = lowering.owners[&item.id].def_id;
            tcx.feed_lowered(def_id, lower_late_item(tcx, &lowering, item));
            def_id
        };
        let function = lower(&items[0]);
        let module = LocalModId::new_unchecked(lower(&around));
        (!self.resolver.is_bound(function)).then_some(Version { function, module })
    }

    /// Forgets which imports and macros `old` uses, because `new` has taken its place. Tells
    /// whether there is still nothing to say about those that nobody uses.
    pub fn forget(&mut self, old: LocalDefId, new: LocalDefId) -> bool {
        self.resolver.forget(old, new, self.expects_unused)
    }
}

impl Version {
    /// Checks the new version up to its types, as every function of a crate is checked. What is
    /// wrong is reported, and ends the session.
    pub fn check(self, tcx: TyCtxt<'_>) {
        tcx.ensure_ok().check_mod_attrs(self.module);
        tcx.ensure_ok().check_mod_unstable_api_usage(self.module);
        passes::emit_delayed_lints_of(tcx, OwnerId { def_id: self.module.to_local_def_id() });
        passes::emit_delayed_lints_of(tcx, OwnerId { def_id: self.function });
        tcx.ensure_ok().typeck(self.function);
        tcx.dcx().abort_if_errors();
    }

    /// Looks for what else there is to say about a version that has passed all checks.
    pub fn lint(self, tcx: TyCtxt<'_>) {
        tcx.ensure_ok().check_mod_privacy(self.module);
        tcx.ensure_ok().lint_mod(self.module);
    }
}

/// Whether all identifiers are that have been read since the last time.
fn are_ascii(sess: &Session) -> bool {
    let names = mem::take(&mut *sess.psess.symbol_gallery.symbols.lock());
    names.keys().all(|name| name.as_str().is_ascii())
}

/// Reads a function that stands for itself: nothing can be said about it only together with what
/// lies around it, nothing inside of it is seen from outside, and whatever follows it is read as if
/// it was not there.
fn read(sess: &Session, name: FileName, text: String) -> Option<Box<ast::Item>> {
    // The end of a line is stored in one way only, so what comes after another one has moved.
    if text.contains('\r') {
        return None;
    }
    let size = text.len();
    let mut parser = unwrap_or_emit_fatal(new_parser_from_source_str(
        &sess.psess,
        name,
        text,
        StripTokens::Nothing,
    ));
    let item = parser
        .parse_item(ForceCollect::No, AllowConstBlockItems::Yes)
        .unwrap_or_else(|error| error.emit().raise_fatal())?;
    // What is left could be a comment, and then what follows may be a part of it.
    let is_all = (item.span.hi() - begin(&item)).to_usize() == size;
    if parser.token != ast::token::Eof || !is_all || !are_ascii(sess) {
        return None;
    }
    is_plain(&item).then_some(item)
}

/// Whether a function is nothing more than a body behind its signature. What its macros make of
/// their calls shows only after they have been expanded.
fn is_plain(item: &ast::Item) -> bool {
    let mut search = Search { finds: false };
    search.visit_item(item);
    !search.finds
}

/// Where the text of an item begins, with its attributes.
fn begin(item: &ast::Item) -> BytePos {
    item.attrs.iter().fold(item.span.lo(), |first, attribute| first.min(attribute.span.lo()))
}

/// Looks for what makes a function more than a body behind its signature.
struct Search {
    finds: bool,
}

impl<'ast> Visitor<'ast> for Search {
    fn visit_item(&mut self, item: &'ast ast::Item) {
        // Only the function itself is visited here. For items inside of it see `visit_stmt`.
        let ItemKind::Fn(function) = &item.kind else {
            self.finds = true;
            return;
        };
        self.finds |= !matches!(function.sig.header.constness, ast::Const::No)
            || function.sig.header.coroutine_kind.is_some();
        visit::walk_item(self, item);
    }

    fn visit_stmt(&mut self, statement: &'ast ast::Stmt) {
        match statement.kind {
            ast::StmtKind::Item(_) => self.finds = true,
            _ => visit::walk_stmt(self, statement),
        }
    }

    fn visit_expr(&mut self, expr: &'ast ast::Expr) {
        match expr.kind {
            ast::ExprKind::Closure(_) | ast::ExprKind::Gen(..) | ast::ExprKind::ConstBlock(_) => {
                self.finds = true
            }
            _ => visit::walk_expr(self, expr),
        }
    }

    fn visit_ty(&mut self, ty: &'ast ast::Ty) {
        match ty.kind {
            ast::TyKind::ImplTrait(..) => self.finds = true,
            _ => visit::walk_ty(self, ty),
        }
    }

    fn visit_anon_const(&mut self, _: &'ast ast::AnonConst) {
        self.finds = true;
    }

    fn visit_attribute(&mut self, attribute: &'ast ast::Attribute) {
        let is_about_itself = match &attribute.kind {
            ast::AttrKind::Normal(_) => match attribute.path()[..] {
                [name] => ABOUT_ITSELF.contains(&name),
                [tool, _] => [sym::clippy, sym::rustfmt].contains(&tool),
                _ => false,
            },
            // The second is what is left of a condition that was looked at.
            ast::AttrKind::DocComment(..) | ast::AttrKind::Synthetic(_) => true,
        };
        self.finds |= !is_about_itself;
        visit::walk_attribute(self, attribute);
    }
}

/// A crate without anything but its modules and their attributes.
struct Outline {
    krate: ast::Crate,
    /// The modules inside of others: the one around it, and its own item without contents. Whoever
    /// does not want functions in a module to change takes the module out.
    modules: LocalDefIdMap<(LocalDefId, ast::Item)>,
    /// Where the first attribute of each function stands that has any.
    first_attributes: LocalDefIdMap<BytePos>,
}

impl Outline {
    fn of(krate: &ast::Crate, names: &ResolverAstLowering<'_>) -> Self {
        let mut modules = LocalDefIdMap::default();
        let mut first_attributes = LocalDefIdMap::default();
        let mut open = vec![(rustc_hir::def_id::CRATE_DEF_ID, &krate.items)];
        while let Some((around, items)) = open.pop() {
            for item in items {
                if let ItemKind::Fn(_) = item.kind
                    && !item.attrs.is_empty()
                {
                    first_attributes.insert(names.owners[&item.id].def_id, begin(item));
                }
                let ItemKind::Mod(safety, ident, ModKind::Loaded(items, inline, spans)) =
                    &item.kind
                else {
                    continue;
                };
                let def_id = names.owners[&item.id].def_id;
                let empty = ModKind::Loaded(ThinVec::new(), *inline, *spans);
                let outline = ast::Item {
                    attrs: item.attrs.clone(),
                    id: item.id,
                    span: item.span,
                    vis: item.vis.clone(),
                    kind: ItemKind::Mod(*safety, *ident, empty),
                    tokens: None,
                };
                modules.insert(def_id, (around, outline));
                open.push((def_id, items));
            }
        }
        let krate = ast::Crate {
            id: krate.id,
            attrs: krate.attrs.clone(),
            items: ThinVec::new(),
            spans: krate.spans,
            is_placeholder: false,
        };
        Outline { krate, modules, first_attributes }
    }

    /// The crate with the modules that lead to `module`, and with `item` in the last one. Also
    /// tells how many modules there are. Modules inside of functions are not known.
    fn around(&self, module: LocalModId, item: Box<ast::Item>) -> Option<(ast::Crate, usize)> {
        let mut module = module.to_local_def_id();
        let mut items = thin_vec![item];
        let mut depth = 0;
        while module != rustc_hir::def_id::CRATE_DEF_ID {
            let (around, outline) = self.modules.get(&module)?;
            let mut outline = outline.clone();
            if let ItemKind::Mod(_, _, ModKind::Loaded(contents, ..)) = &mut outline.kind {
                *contents = items;
            }
            items = thin_vec![Box::new(outline)];
            module = *around;
            depth += 1;
        }
        Some((ast::Crate { items, ..self.krate.clone() }, depth))
    }
}

/// What lies in the last of the modules that `Outline::around` has put into each other.
fn innermost(krate: &mut ast::Crate, depth: usize) -> &mut ThinVec<Box<ast::Item>> {
    let mut items = &mut krate.items;
    for _ in 0..depth {
        let ItemKind::Mod(_, _, ModKind::Loaded(contents, ..)) = &mut items[0].kind else {
            unreachable!("the outline of a crate holds nothing but modules");
        };
        items = contents;
    }
    items
}

/// The syntax tree of a module that holds one item.
fn module_with(
    id: ast::NodeId,
    ident: rustc_span::Ident,
    span: Span,
    item: Box<ast::Item>,
) -> ast::Item {
    let spans = ast::ModSpans { inner_span: span, inject_use_span: span };
    ast::Item {
        attrs: AttrVec::new(),
        id,
        span,
        vis: ast::Visibility { kind: ast::VisibilityKind::Inherited, span: span.shrink_to_lo() },
        kind: ItemKind::Mod(
            ast::Safety::Default,
            ident,
            ModKind::Loaded(thin_vec![item], ast::Inline::Yes, spans),
        ),
        tokens: None,
    }
}
