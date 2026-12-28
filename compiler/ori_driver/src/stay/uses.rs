//! Whether the same is used in a crate as before after a function has changed.

use rustc_data_structures::fx::{FxHashMap, FxHashSet};
use rustc_middle::ty::TyCtxt;
use rustc_passes::dead::{live_by_themselves, used_by};
use rustc_span::def_id::LocalDefId;

/// What the items of a crate use.
pub struct Uses {
    by_item: FxHashMap<LocalDefId, Vec<LocalDefId>>,
    /// What counts as used in any case.
    first: Vec<LocalDefId>,
    /// Whether something is expected not to be used.
    expects_unused: bool,
}

impl Uses {
    pub fn of(tcx: TyCtxt<'_>, expects_unused: bool) -> Uses {
        let mut uses = Uses { by_item: FxHashMap::default(), first: live_by_themselves(tcx), expects_unused };
        uses.each(tcx, |_| true);
        uses
    }

    /// Notes that something else stands for a function now. Tells whether everything is still used that was used before,
    /// and nothing that is expected not to be. It says no as well if that takes more than following from each item to
    /// those that it names.
    pub fn replace(&mut self, tcx: TyCtxt<'_>, function: LocalDefId, [old, new]: [LocalDefId; 2]) -> bool {
        let before = self.by_item.remove(&function).unwrap_or_else(|| used_by(tcx, old));
        let now = used_by(tcx, new);
        let could_be_first = self.expects_unused && now.iter().any(|item| !before.contains(item));
        let lost = before.into_iter().filter(|item| !now.contains(item)).collect();
        self.by_item.insert(function, now);
        !could_be_first && self.are_used(tcx, lost)
    }

    fn are_used(&mut self, tcx: TyCtxt<'_>, mut wanted: FxHashSet<LocalDefId>) -> bool {
        if !wanted.is_empty() {
            self.each(tcx, |item| {
                wanted.remove(&item);
                !wanted.is_empty()
            });
        }
        wanted.is_empty()
    }

    /// Goes to every item that is used, for as long as it is told to go on.
    fn each(&mut self, tcx: TyCtxt<'_>, mut goes_on: impl FnMut(LocalDefId) -> bool) {
        let mut open = self.first.clone();
        let mut seen: FxHashSet<LocalDefId> = FxHashSet::default();
        while let Some(item) = open.pop() {
            if seen.insert(item) {
                if !goes_on(item) {
                    return;
                }
                open.extend_from_slice(self.by_item.entry(item).or_insert_with(|| used_by(tcx, item)));
            }
        }
    }
}
