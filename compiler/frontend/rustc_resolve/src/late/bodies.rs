//! Resolves the names in the body of a function all at once.
//!
//! What a body says by itself is worked out beforehand, for a group of bodies side by side: which
//! names are its own variables, and what it takes from around it. What is left for the one thread
//! that has all modules at hand is to look up each of those names once.
//!
//! This is only for bodies in which nothing is wrong. As soon as there is something to say about a
//! name, nothing is recorded, and the body is walked name by name, which is what all messages are
//! made for.

#[cfg(debug_assertions)]
mod name_by_name;
mod outline;

use std::collections::BTreeSet;
use std::{mem, vec};

use outline::{Outline, Place, Taken, Use, outlines};
use rustc_ast::visit::Visitor;
use rustc_ast::{AnonConst, AssocItemKind, Block, ExprKind, NodeId, Path};
use rustc_data_structures::fx::FxHashMap;
use rustc_errors::LintBuffer;
use rustc_hir::def::Namespace::{self, *};
use rustc_hir::def::{CtorKind, DefKind, PartialRes};
use rustc_hir::find_attr;
use rustc_span::{Ident, Span};

use super::{AnonConstKind, IsRepeatExpr, LateResolutionVisitor, LifetimeRibKind, RibKind};
use crate::ident::{Bound, InRibs};
use crate::{
    AmbiguityError, Finalize, LateDecl, ModuleOrUniformRoot, PathResult, PrivacyError, Res,
    Resolver, Segment, Used,
};

/// What bodies of functions say about their names by themselves.
pub(super) struct Outlines<'ast> {
    /// The bodies that nobody has looked at yet, in the order in which they are resolved.
    bodies: vec::IntoIter<&'ast Block>,
    /// The outlines that have been made but not been used yet, by the numbers of the bodies.
    /// `None` for those that have no outline.
    made: FxHashMap<NodeId, Option<Outline<'ast>>>,
}

impl<'ast> Outlines<'ast> {
    /// Outlines are made for this many bodies together, shortly before the first of them is
    /// resolved. So there is enough to do for all threads, but only a few are held at a time.
    const GROUP: usize = 1024;

    pub(super) fn of(bodies: Vec<&'ast Block>) -> Outlines<'ast> {
        Outlines { bodies: bodies.into_iter(), made: FxHashMap::default() }
    }

    /// The outline of this body, if it has one.
    fn take(&mut self, body: &Block) -> Option<Outline<'ast>> {
        while !self.made.contains_key(&body.id) && self.bodies.len() > 0 {
            let group: Vec<_> = self.bodies.by_ref().take(Self::GROUP).collect();
            self.made.extend(outlines(&group));
        }
        self.made.remove(&body.id)?
    }
}

/// What there will be to say once all names are resolved.
#[derive(Default)]
struct Said<'ra> {
    lints: LintBuffer,
    privacy: Vec<PrivacyError<'ra>>,
    ambiguity: Vec<AmbiguityError<'ra>>,
    macro_exports: BTreeSet<(Span, Span)>,
}

impl<'ra> Said<'ra> {
    fn swap(&mut self, r: &mut Resolver<'ra, '_>) {
        mem::swap(&mut self.lints, &mut r.lint_buffer);
        mem::swap(&mut self.privacy, &mut r.privacy_errors);
        mem::swap(&mut self.ambiguity, &mut r.ambiguity_errors);
        mem::swap(&mut self.macro_exports, &mut r.macro_expanded_macro_export_errors);
    }

    fn has_errors(&self) -> bool {
        !(self.privacy.is_empty() && self.ambiguity.is_empty() && self.macro_exports.is_empty())
    }

    fn is_empty(&self) -> bool {
        self.lints.map.is_empty() && !self.has_errors()
    }
}

impl<'ast, 'ra, 'tcx> LateResolutionVisitor<'_, 'ast, 'ra, 'tcx> {
    /// Resolves all names in the body of a function.
    pub(super) fn resolve_body(&mut self, body: &'ast Block) {
        if let Some(outline) = self.outlines.take(body)
            && let Some(meanings) = self.look_up_all(&outline)
        {
            #[cfg(debug_assertions)]
            let expected = self.resolve_name_by_name(body);
            self.record_all(outline, meanings);
            #[cfg(debug_assertions)]
            expected.compare(self.r);
        } else {
            self.visit_block(body);
        }
    }

    /// Looks up all paths and constants that a body takes from around it, in the order of its
    /// outline. `None` if there is something to say about any name in the body.
    fn look_up_all(&mut self, outline: &Outline<'ast>) -> Option<Vec<PartialRes>> {
        let mut said = Said::default();
        said.swap(self.r);
        let meanings = self.try_to_look_up_all(outline);
        said.swap(self.r);
        meanings.filter(|_| said.is_empty())
    }

    fn try_to_look_up_all(&mut self, outline: &Outline<'ast>) -> Option<Vec<PartialRes>> {
        if !outline.variables.iter().all(|name| self.may_be_variable(*name)) {
            return None;
        }
        let mut meanings = Vec::with_capacity(outline.uses.len());
        for taken in &outline.uses {
            match taken.what {
                Taken::Path { node, path, place } => {
                    meanings.push(self.look_up_path(node, path, place)?);
                }
                Taken::Constant { name, .. } => meanings.push(self.look_up_constant(name)?),
                // It is looked up once more when it is recorded.
                Taken::Length(length, repeats) => {
                    self.look_up_length(length, repeats)?;
                }
                Taken::Again { .. }
                | Taken::Traits { .. }
                | Taken::Reference(_)
                | Taken::Lifetime(..) => {}
            }
        }
        Some(meanings)
    }

    /// Whether a variable can have this name. Whoever takes that of a constant is told so.
    fn may_be_variable(&mut self, name: Ident) -> bool {
        match self.maybe_resolve_ident_in_lexical_scope(name, ValueNS) {
            None => true,
            Some(LateDecl::Decl(decl)) if decl.is_ambiguity_recursive() => false,
            Some(decl) => matches!(
                decl.res(),
                Res::Local(_) | Res::Err | Res::Def(DefKind::Fn | DefKind::AssocFn, _)
            ),
        }
    }

    /// What a name in a pattern means that could also declare a variable. `None` if it does.
    fn look_up_constant(&mut self, name: Ident) -> Option<PartialRes> {
        let decl = self.maybe_resolve_ident_in_lexical_scope(name, ValueNS)?;
        let res = decl.res();
        let Res::Def(
            DefKind::Ctor(_, CtorKind::Const)
            | DefKind::Const { .. }
            | DefKind::AssocConst { .. }
            | DefKind::ConstParam,
            _,
        ) = res
        else {
            return None;
        };
        if let LateDecl::Decl(decl) = decl {
            if decl.is_ambiguity_recursive() {
                return None;
            }
            self.r.record_use(name, decl, Used::Other);
        }
        Some(PartialRes::new(res))
    }

    /// What the path means that says how long an array is.
    fn look_up_length(
        &mut self,
        length: &'ast AnonConst,
        repeats: IsRepeatExpr,
    ) -> Option<PartialRes> {
        let ExprKind::Path(None, path) = &length.value.kind else {
            return None;
        };
        let is_trivial = length.value.is_potential_trivial_const_arg();
        let mut meaning = None;
        self.resolve_anon_const_manual(is_trivial, AnonConstKind::ConstArg(repeats), |this| {
            meaning = this.look_up_path(length.value.id, path, Place::Expr);
        });
        meaning
    }

    /// What a path means, for the node that stands for it and those of its segments. `None` if
    /// nobody may write it in this place.
    fn look_up_path(&mut self, node: NodeId, path: &'ast Path, place: Place) -> Option<PartialRes> {
        let source = place.source();
        let ns = source.namespace();
        let finalize = Finalize::new(node, path.span);
        let meaning = if let [name] = &path.segments[..] {
            PartialRes::new(self.look_up_name(name.ident, ns, finalize)?)
        } else {
            // Whoever finalizes says right away what is wrong with a name from the ribs.
            self.look_in_ribs(path.segments[0].ident, TypeNS, None)?;
            match self.resolve_path(&Segment::from_path(path), Some(ns), Some(finalize), source) {
                PathResult::NonModule(meaning) => meaning,
                // Enums and traits are modules too.
                PathResult::Module(ModuleOrUniformRoot::Module(module)) if !module.is_normal() => {
                    PartialRes::new(module.res()?)
                }
                _ => return None,
            }
        };
        let is_accepted = match meaning.full_res() {
            Some(res) => self.may_be_named(res, path, place),
            // The rest of the path is for type checking.
            None => meaning.base_res() != Res::Err,
        };
        is_accepted.then_some(meaning)
    }

    fn look_up_name(&mut self, name: Ident, ns: Namespace, finalize: Finalize) -> Option<Res> {
        match self.look_in_ribs(name, ns, Some(finalize))? {
            InRibs::Bound(bound) => Some(bound.res),
            InRibs::Item(decl) => Some(decl.res()),
            InRibs::Module(module) => {
                let (scope, finalize) = (&self.parent_scope, Some(finalize));
                let decl =
                    self.r.resolve_ident_from_module(name, ns, module, scope, finalize, None)?;
                Some(decl.res())
            }
        }
    }

    /// Looks for a name in the ribs around the body. `None` if one of them has it, but the body may
    /// not use it.
    fn look_in_ribs(
        &mut self,
        name: Ident,
        ns: Namespace,
        finalize: Option<Finalize>,
    ) -> Option<InRibs<'ra>> {
        let ribs = &self.ribs[ns];
        let found = self.r.find_in_ribs(name, ns, &self.parent_scope, finalize, ribs, None);
        if let InRibs::Bound(bound @ Bound { rib, res, .. }) = found {
            // That a variable belongs to another function only comes out when somebody finalizes.
            let is_item = |kind| matches!(kind, RibKind::Item(..) | RibKind::AssocItem);
            if matches!(res, Res::Local(_)) && ribs[rib + 1..].iter().any(|rib| is_item(rib.kind))
                || self.r.validate_res_from_ribs(bound, false, ribs, None) == Res::Err
            {
                return None;
            }
        }
        Some(found)
    }

    /// Whether a path with this meaning may stand in this place, with nothing more to do and
    /// nothing to say about it.
    fn may_be_named(&self, res: Res, path: &Path, place: Place) -> bool {
        // In the place of a type, a trait stands for any type that has it.
        let is_trait = matches!(res, Res::Def(DefKind::Trait | DefKind::TraitAlias, _));
        place.source().is_expected(res)
            && !is_trait
            && !self.takes_constants(res)
            && !self.has_name_of_associated_type(path)
    }

    /// Whether some of the arguments in a call of this function are constants, so that they are
    /// resolved in another way.
    fn takes_constants(&self, res: Res) -> bool {
        match res {
            Res::Def(DefKind::Fn | DefKind::AssocFn, function) if !function.is_local() => {
                find_attr!(self.r.tcx, function, RustcLegacyConstGenerics { .. })
            }
            _ => false,
        }
    }

    /// Whether the trait that is being resolved has an associated type of the same name. There is a
    /// hint for whoever has meant that one.
    fn has_name_of_associated_type(&self, path: &Path) -> bool {
        let ([name], Some(items)) =
            (&path.segments[..], self.diag_metadata.current_trait_assoc_items)
        else {
            return false;
        };
        items.iter().any(|item| match &item.kind {
            AssocItemKind::Type(alias) => alias.ident == name.ident,
            _ => false,
        })
    }

    /// Records what all names in a body mean, once everything in it has been looked up.
    fn record_all(&mut self, outline: Outline<'ast>, meanings: Vec<PartialRes>) {
        let mut meanings = meanings.into_iter();
        for &Use { what, parameter_of } in &outline.uses {
            match parameter_of {
                None => self.record(what, &mut meanings),
                Some(binder) => {
                    let kind =
                        LifetimeRibKind::AnonymousCreateParameter { binder, report_in_path: false };
                    self.with_lifetime_rib(kind, |this| this.record(what, &mut meanings));
                }
            }
        }
        self.r.current_owner.names = outline.names;
    }

    fn record(&mut self, what: Taken<'ast>, meanings: &mut impl Iterator<Item = PartialRes>) {
        let mut next = || meanings.next().expect("whatever is recorded has been looked up");
        match what {
            Taken::Path { node, path, place } => {
                let meaning = next();
                let segments = Segment::from_path(path);
                let source = place.source();
                let finalize = Finalize::new(node, path.span);
                if meaning.unresolved_segments() > 0 {
                    self.leave_to_typeck(&segments, source, finalize);
                }
                self.record_path(&segments, meaning, source, finalize);
            }
            Taken::Again { first, path, place } => {
                let meaning = self.r.partial_res_map[&first];
                let segments = Segment::from_path(path);
                let source = place.source();
                self.resolve_elided_lifetimes_in_path(meaning, &segments, source, path.span);
            }
            Taken::Constant { node, .. } => self.r.record_partial_res(node, next()),
            Taken::Traits { node, name } => self.record_traits_in_scope(node, name),
            Taken::Reference(ty) => {
                let start = self.r.tcx.sess.source_map().start_point(ty.span);
                self.resolve_elided_lifetime(ty.id, start);
            }
            Taken::Lifetime(lifetime, context) => self.resolve_lifetime(lifetime, context),
            Taken::Length(length, repeats) => {
                self.resolve_anon_const(length, AnonConstKind::ConstArg(repeats));
            }
        }
    }
}
