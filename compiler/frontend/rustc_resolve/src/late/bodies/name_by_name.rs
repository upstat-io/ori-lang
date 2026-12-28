//! Checks what outlines lead to, in debug builds: each body is walked name by name as well, and
//! both ways have to come to the same.

use std::mem;

use rustc_ast::node_id::NodeMap;
use rustc_ast::visit::Visitor;
use rustc_ast::{Block, NodeId};
use rustc_hir::def::{LifetimeRes, PartialRes};
use rustc_hir::{MissingLifetimeKind, TraitCandidate};
use rustc_middle::ty::BodyName;
use rustc_span::Ident;

use super::Said;
use crate::late::LateResolutionVisitor;
use crate::{Res, Resolver};

/// What is known about the names in a body.
#[derive(Default)]
struct Known<'tcx> {
    meanings: NodeMap<PartialRes>,
    labels: NodeMap<NodeId>,
    traits: NodeMap<&'tcx [TraitCandidate<'tcx>]>,
    lifetimes: NodeMap<LifetimeRes>,
    new_lifetimes: NodeMap<Vec<(Ident, NodeId, MissingLifetimeKind)>>,
}

impl<'tcx> Known<'tcx> {
    fn swap(&mut self, r: &mut Resolver<'_, 'tcx>) {
        mem::swap(&mut self.meanings, &mut r.partial_res_map);
        mem::swap(&mut self.labels, &mut r.current_owner.label_res_map);
        mem::swap(&mut self.traits, &mut r.current_owner.trait_map);
        mem::swap(&mut self.lifetimes, &mut r.current_owner.lifetimes_res_map);
        mem::swap(&mut self.new_lifetimes, &mut r.current_owner.extra_lifetime_params_map);
    }
}

/// What the outline of a body has to lead to.
pub(super) struct Expected<'tcx> {
    known: Known<'tcx>,
    /// Nodes from here on stand for something that the source leaves out. They get their numbers in
    /// another order.
    first_new: NodeId,
}

impl<'ast, 'tcx> LateResolutionVisitor<'_, 'ast, '_, 'tcx> {
    /// Finds out what the names in a body mean, but records nothing.
    pub(super) fn resolve_name_by_name(&mut self, body: &'ast Block) -> Expected<'tcx> {
        let first_new = self.r.next_node_id;
        let needless = self.r.potentially_unnecessary_qualifications.len();
        let mut said = Said::default();
        let mut known = Known::default();
        said.swap(self.r);
        known.swap(self.r);
        self.visit_block(body);
        known.swap(self.r);
        said.swap(self.r);
        assert!(!said.has_errors(), "there is something to say about {:?}", body.span);
        self.r.potentially_unnecessary_qualifications.truncate(needless);
        self.r.next_node_id = first_new;
        Expected { known, first_new }
    }
}

impl<'tcx> Expected<'tcx> {
    /// Stops if anything that is known by now is something else.
    pub(super) fn compare(&self, r: &Resolver<'_, 'tcx>) {
        let owner = &r.current_owner;
        let Known { meanings, labels, traits, lifetimes, new_lifetimes } = &self.known;

        all(meanings, |node, expected| {
            let meaning = match owner.names.get(node) {
                BodyName::Local(variable) => Some(PartialRes::new(Res::Local(variable))),
                BodyName::Recorded(node) => r.partial_res_map.get(&node).copied(),
            };
            let parts = |meaning: PartialRes| (meaning.base_res(), meaning.unresolved_segments());
            assert_eq!(
                meaning.map(parts),
                Some(parts(*expected)),
                "{node:?} in {:?}",
                owner.def_id,
            );
        });
        all(labels, |node, expected| {
            assert_eq!(
                owner.get_label_res(node),
                Some(*expected),
                "{node:?} in {:?}",
                owner.def_id
            );
        });
        all(traits, |node, expected| {
            let found = owner.get_traits(node).unwrap_or_default();
            assert_eq!(
                format!("{found:?}"),
                format!("{expected:?}"),
                "{node:?} in {:?}",
                owner.def_id
            );
        });
        all(lifetimes, |node, expected| {
            let found = owner.lifetimes_res_map.get(&node);
            assert!(
                node >= self.first_new || found.is_some_and(|found| are_same(found, expected)),
                "{node:?} in {:?} is {found:?} instead of {expected:?}",
                owner.def_id,
            );
        });
        all(new_lifetimes, |binder, expected| {
            let found = owner.extra_lifetime_params_map.get(&binder).map_or(&[][..], Vec::as_slice);
            let without_numbers =
                |(name, _, kind): &(Ident, NodeId, MissingLifetimeKind)| (*name, name.span, *kind);
            assert!(
                found.iter().map(without_numbers).eq(expected.iter().map(without_numbers)),
                "{binder:?} in {:?} gets {found:?} instead of {expected:?}",
                owner.def_id,
            );
        });
    }
}

fn all<T>(map: &NodeMap<T>, check: impl Fn(NodeId, &T)) {
    let _: bool = map.items().all(|(node, value)| {
        check(*node, value);
        true
    });
}

/// Whether two lifetimes are the same, up to the numbers of the nodes that were made for them.
fn are_same(one: &LifetimeRes, other: &LifetimeRes) -> bool {
    match (*one, *other) {
        (
            LifetimeRes::ElidedAnchor { start, end },
            LifetimeRes::ElidedAnchor { start: other_start, end: other_end },
        ) => end.as_u32() - start.as_u32() == other_end.as_u32() - other_start.as_u32(),
        (LifetimeRes::Fresh { kind, .. }, LifetimeRes::Fresh { kind: other, .. }) => kind == other,
        _ => one == other,
    }
}
