//! Which variables a loop changes. A graph has to know that where the loop begins.

use rustc_data_structures::fx::FxIndexSet;
use rustc_hir::def::Res;
use rustc_hir::{Expr, ExprKind, HirId, HirIdMap, QPath};

/// For each loop of a function, the variables that are given a value inside of it, in the order of the source.
#[derive(Default)]
pub struct Assigned {
    loops: HirIdMap<FxIndexSet<HirId>>,
    /// The loops around the code that is being looked at.
    around: Vec<HirId>,
}

impl Assigned {
    /// Forgets the function that it knows about. The next one is looked through from the outside in: each of its
    /// expressions is entered before those inside of it, and left after them.
    pub fn restart(&mut self) {
        self.loops.clear();
        self.around.clear();
    }

    pub fn enter(&mut self, e: &Expr<'_>) {
        match e.kind {
            ExprKind::Assign(to, ..) | ExprKind::AssignOp(_, to, _) if let Some(variable) = variable(to) => {
                for around in &self.around {
                    self.loops.entry(*around).or_default().insert(variable);
                }
            }
            ExprKind::Loop(..) => {
                self.loops.entry(e.hir_id).or_default();
                self.around.push(e.hir_id);
            }
            _ => {}
        }
    }

    pub fn leave(&mut self, e: &Expr<'_>) {
        if let ExprKind::Loop(..) = e.kind {
            self.around.pop();
        }
    }

    pub fn in_loop(&self, id: HirId) -> impl Iterator<Item = HirId> {
        self.loops[&id].iter().copied()
    }
}

/// The variable that an expression names.
pub fn variable(e: &Expr<'_>) -> Option<HirId> {
    match e.kind {
        ExprKind::Path(QPath::Resolved(None, path)) => match path.res {
            Res::Local(id) => Some(id),
            _ => None,
        },
        _ => None,
    }
}
