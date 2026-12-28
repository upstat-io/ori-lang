//! What the first steps have found out about a function, for those that decide and write.

use ori_graph::{Def, GraphRef, Node, Op, Order, Region, Value};

use crate::convention::{Registers, takes_place};
use crate::lives::Lives;
use crate::values::{Role, Values};

#[derive(Clone, Copy)]
pub struct Known<'f> {
    pub g: &'f GraphRef<'f>,
    pub order: &'f Order,
    pub values: &'f Values,
    pub lives: &'f Lives,
    pub registers: Registers,
}

impl Known<'_> {
    /// Whether a value is read in a region or further inside.
    pub fn is_read_in(&self, region: Region, value: Value) -> bool {
        self.lives.is_read(value, self.order.start(region), self.order.end(region))
    }

    /// Whether a value is still read behind a node, in the same region or when the program leaves that.
    pub fn is_read_after(&self, node: Node, value: Value) -> bool {
        let region = self.g.node_region[node.index()];
        self.lives.is_read(value, self.order.behind(node), self.order.end(region))
    }

    /// Whether a value that is there from this place on is still needed after a call that comes in between.
    pub fn survives_call(&self, value: Value, made: u32) -> bool {
        self.lives.call_before(value) > made
    }

    /// Whether nothing reads a value but the code that comes next, so that it can wait in `rax` until then.
    pub fn is_passed_on(&self, value: Value) -> bool {
        let Known { g, order, values, lives, .. } = *self;
        let Def::Output(maker, 0) = g.def(value) else { return false };
        let mut next = values.next(maker);
        match g.op(maker) {
            Op::Gamma | Op::Theta => return false,
            Op::AddOverflow | Op::SubOverflow | Op::MulOverflow => {
                // The branch that reads the flags uses no register, and neither does a way in which nothing happens.
                let is_empty = |way| !values.ends(way) || values.first(way).is_none();
                if values.role(maker) != Role::Flags
                    || !g.regions_of(next).all(is_empty)
                    || values.own_outputs(g, next).any(|(_, output)| values.is_read(output))
                {
                    return false;
                }
                next = values.next(next);
            }
            _ => {}
        }
        values.counts()[value.index()] == 1
            && !next.is_none()
            && !matches!(g.op(next), Op::Call | Op::Theta)
            && lives.end(value) == order.node(next) + 1
    }

    /// The parameters that the function reads, each with its number among all that are handed over.
    pub fn parameters(&self) -> impl Iterator<Item = (usize, Value)> {
        let Known { g, values, .. } = *self;
        let handed_over = g.args(GraphRef::ROOT).filter(|value| takes_place(g.kind_of(*value)));
        handed_over.enumerate().filter(|(_, value)| values.is_read(*value))
    }

    /// The size with which a value is moved. Small numbers always fill 32 bits, as their own type extends them.
    pub fn width(&self, value: Value) -> u32 {
        if self.g.size_of(value) == 8 { 8 } else { 4 }
    }
}
