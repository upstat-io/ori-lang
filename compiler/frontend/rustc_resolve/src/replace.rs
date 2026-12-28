//! Resolving a function that takes the place of another one.
//!
//! A resolver that stays after its crate is done can take in a new version of a function. The new
//! version becomes a definition of its own, with the parent and the name of the old one. The old
//! one stays as well, and its name goes on leading to it, also inside of the new version. So
//! everything that is known about the crate stays true.
//!
//! What has to be said about a crate as a whole, such as which imports nobody uses, is not worked
//! out here again. The functions below say when a new version changes any of it, or when there is
//! something to say about the new version itself. Then the whole crate has to be compiled anew.

use rustc_ast::{Crate, Item, NodeId};
use rustc_data_structures::fx::{FxHashMap, FxHashSet};
use rustc_expand::base::{SyntaxExtension, SyntaxExtensionKind};
use rustc_hir::def::DefKind;
use rustc_hir::def_id::{LocalDefId, LocalDefIdMap};
use rustc_middle::ty::{PerOwnerResolverData, ResolverAstLowering, Visibility};
use rustc_session::lint::builtin::UNUSED_QUALIFICATIONS;
use rustc_span::def_id::LocalModId;
use rustc_span::{DUMMY_SP, ExpnId, LocalExpnId, Span, Symbol, sym};

use crate::imports::Import;
use crate::macros::MacroRulesScopeRef;
use crate::{InvocationParent, ModuleKind, ParentScope, Resolver, ResolverOutputs, diagnostics};

/// The built-in macros that make the same of the same text, wherever it stands and whenever it is
/// read.
const DEPEND_ON_NOTHING: [Symbol; 4] = [sym::cfg, sym::cfg_select, sym::concat, sym::stringify];

/// What a resolver that stays notes about the definitions of a crate.
#[derive(Default)]
pub(crate) struct Users<'ra> {
    /// Who uses each import.
    imports: FxHashMap<Import<'ra>, Vec<LocalDefId>>,
    /// Who uses each rule of the macros that the crate defines. A macro is used if one of its rules
    /// is.
    rules: FxHashMap<(NodeId, usize), Vec<LocalDefId>>,
    /// Who calls a macro that makes something else of the same text in another place, or at another
    /// time.
    bound: FxHashSet<LocalDefId>,
    /// The macros by example that are in scope where a function stands.
    scopes: FxHashMap<LocalDefId, MacroRulesScopeRef<'ra>>,
    /// The calls of macros that tell where they stand.
    told: Vec<Span>,
}

impl<'ra> Users<'ra> {
    pub(crate) fn note_import(&mut self, import: Import<'ra>, user: LocalDefId) {
        note(self.imports.entry(import).or_default(), user);
    }

    pub(crate) fn note_rule(&mut self, rule: (NodeId, usize), user: LocalDefId) {
        note(self.rules.entry(rule).or_default(), user);
    }

    pub(crate) fn note_scope(&mut self, function: LocalDefId, scope: MacroRulesScopeRef<'ra>) {
        self.scopes.insert(function, scope);
    }

    pub(crate) fn note_call(&mut self, caller: LocalDefId, called: &SyntaxExtension, place: Span) {
        if let Some(sym::line | sym::column) = called.builtin_name {
            self.told.push(place);
        }
        let is_bound = match called.kind {
            SyntaxExtensionKind::MacroRules(_) | SyntaxExtensionKind::NonMacroAttr => false,
            _ => !called.builtin_name.is_some_and(|name| DEPEND_ON_NOTHING.contains(&name)),
        };
        if is_bound {
            self.bound.insert(caller);
        }
    }
}

fn note(users: &mut Vec<LocalDefId>, user: LocalDefId) {
    if users.last() != Some(&user) {
        users.push(user);
    }
}

impl<'ra, 'tcx> Resolver<'ra, 'tcx> {
    /// Notes from now on who uses what. Has to be called before anything is resolved.
    pub fn note_users(&mut self) {
        self.users = Some(Users::default());
    }

    fn users(&self) -> &Users<'ra> {
        self.users.as_ref().expect("nobody has noted who uses what")
    }

    /// Hands out all that was found about the crate, and stays for new versions of its functions.
    pub fn outputs_so_far(&mut self) -> ResolverOutputs<'tcx> {
        // The names of the crate's definitions go on being told apart by the same numbers.
        let disambiguators = self.disambiguators.clone();
        // They have been turned into lints.
        self.potentially_unnecessary_qualifications.clear();
        self.outputs(disambiguators)
    }

    /// The places whose line or column the program tells, which is where the outermost macro is
    /// called.
    pub fn told_places(&self) -> impl Iterator<Item = Span> {
        self.users().told.iter().map(|call| call.source_callsite())
    }

    /// Whether what a definition calls makes something else of the same text in another place, or
    /// at another time.
    pub fn is_bound(&self, definition: LocalDefId) -> bool {
        self.users().bound.contains(&definition)
    }

    /// Makes what is expanded next a part of `module`, with the macros in scope that `function`
    /// sees. Its names are put where nobody looks for them.
    pub fn enter(&mut self, module: LocalModId, function: LocalDefId) {
        // Every definition has a place here, also those that did not come from the resolver.
        let positions = &self.tcx.untracked().source_span;
        for _ in positions.len()..self.tcx.definitions_untracked().num_definitions() {
            positions.push(DUMMY_SP);
        }

        let around = self.local_module_map[&module.to_local_def_id()];
        let owner = self.next_node_id();
        self.owners.insert(owner, PerOwnerResolverData::new(owner, module.to_local_def_id()));
        let parent = InvocationParent {
            parent_def: module.to_local_def_id(),
            owner,
            ..InvocationParent::ROOT
        };
        self.invocation_parents.insert(LocalExpnId::ROOT, parent);
        let block = self.new_local_module(
            Some(around),
            ModuleKind::Block,
            ExpnId::root(),
            around.span,
            around.no_implicit_prelude,
        );
        let macro_rules = self.users().scopes[&function];
        let scope = ParentScope { macro_rules, ..ParentScope::module(block, self.arenas) };
        self.invocation_parent_scopes.insert(LocalExpnId::ROOT, scope);
    }

    /// Defines another module inside of `module`, which nothing leads to.
    pub fn define_module(&mut self, module: LocalModId, name: Symbol, span: Span) -> NodeId {
        let id = self.next_node_id();
        let parent = module.to_local_def_id();
        let feed =
            self.create_def(parent, id, Some(name), DefKind::Mod, ExpnId::root(), span, true);
        self.owners.insert(id, PerOwnerResolverData::new(id, feed.def_id()));
        self.feed_visibility(feed, Visibility::Restricted(module));
        id
    }

    /// Resolves the names in a function that was expanded inside of `module`. `krate` is the crate
    /// with as much around the function as there is. Tells whether there is nothing to say about
    /// the names, apart from what is in the buffer for lints.
    pub fn resolve_in(&mut self, module: LocalModId, krate: &Crate, item: &Item) -> bool {
        self.finalize_macro_resolutions(krate);
        let mut path = vec![];
        let mut inner = self.local_module_map[&module.to_local_def_id()];
        while let Some(outer) = inner.parent {
            path.push(inner);
            inner = outer.expect_local();
        }
        path.reverse();
        let missing = self.late_resolve_item(&path, item);
        let has_missing = !missing.is_empty();
        missing.into_iter().for_each(|error| error.err.cancel());

        for needless in std::mem::take(&mut self.potentially_unnecessary_qualifications) {
            self.lint_buffer.buffer_lint(
                UNUSED_QUALIFICATIONS,
                needless.node_id,
                needless.path_span,
                diagnostics::UnusedQualifications { removal_span: needless.removal_span },
            );
        }
        !(has_missing
            || self.misses_crate.get()
            || !self.privacy_errors.is_empty()
            || !self.ambiguity_errors.is_empty()
            || !self.delayed_vis_resolution_errors.is_empty()
            || !self.macro_expanded_macro_export_errors.is_empty())
    }

    /// Hands out what lowering has to know about what was resolved since the last time. All of it
    /// belongs to the item `id`.
    pub fn lowering_of(&mut self, id: NodeId) -> ResolverAstLowering<'tcx> {
        let item = self.owners[&id].def_id;
        let mut disambiguators = LocalDefIdMap::default();
        if let Some(state) = self.disambiguators.remove(&item) {
            disambiguators.insert(item, state);
        }
        self.for_lowering(disambiguators)
    }

    /// Forgets what `old` uses, since `new` has taken its place. Tells whether everything is still
    /// used that was used before, and if somebody `expects_unused`, that nothing is used for the
    /// first time.
    pub fn forget(&mut self, old: LocalDefId, new: LocalDefId, expects_unused: bool) -> bool {
        let users = self.users.as_mut().expect("nobody has noted who uses what");
        let mut is_the_same = true;
        #[allow(rustc::potential_query_instability)] // The order makes no difference.
        for users in users.imports.values_mut().chain(users.rules.values_mut()) {
            let was_used = users.iter().any(|user| *user != new);
            users.retain(|user| *user != old);
            let is_used = !users.is_empty();
            is_the_same &= was_used == is_used || !was_used && !expects_unused;
        }
        is_the_same
    }
}
