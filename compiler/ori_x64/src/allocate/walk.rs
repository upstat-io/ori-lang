//! Goes through a function in the order in which it runs, and keeps an eye on which places are in use.
//!
//! Every way of a choice starts with the same places in use, because only one of them runs. No step goes into a region by
//! calling itself: what is still to be done waits in a list. So regions can lie inside each other as deeply as a program
//! likes.

use ori_graph::{Def, GraphRef, Node, Op, Region, Value};

use super::places::{Held, Places};
use crate::known::Known;
use crate::rows::fill;

/// Where a value would do best.
pub struct Wish<N> {
    /// What the value becomes at the end of its region, or none. If both have the same place, nothing has to move.
    pub becomes: Value,
    /// Finds the place of something that it is made of. Nobody has to know that if the first wish comes true.
    pub near: N,
}

/// A row of places of one kind.
pub trait Row: Sized {
    /// How many places it has from the beginning.
    const COUNT: usize;

    /// The number of the place that a value has here, if it has one.
    fn place_of(&self, value: Value) -> Option<usize>;

    /// Whether a value is still to get a place here.
    fn wants(&self, known: Known, value: Value) -> bool;

    /// Gives a value a place, or decides that it gets none. The value is there from `made` on.
    fn put<N>(&mut self, known: Known, value: Value, made: u32, places: &mut Places, wish: Wish<N>)
    where
        N: FnOnce(&Self, &mut Places) -> Option<usize>;

    /// Gives the function's parameters their places. All of them are there from the beginning.
    fn put_parameters(&mut self, known: Known, places: &mut Places);

    /// The place of what a value becomes, if it is free for the value from `made` on.
    fn goal(&self, known: Known, becomes: Value, made: u32, places: &Places) -> Option<usize> {
        if becomes.is_none() {
            return None;
        }
        self.place_of(becomes).filter(|place| places.is_free_to_end(known.lives, *place, made))
    }
}

#[derive(Default)]
pub struct Walk {
    /// By value: the one that it becomes at the end of its region, or none.
    becomes: Vec<Value>,
    places: Places,
    /// What is still to be done, the next step last.
    open: Vec<Step>,
}

/// Something that is still to be done.
#[derive(Clone, Copy)]
enum Step {
    /// Going on from a node to the end of its region.
    From(Node),
    /// Going through a way of a choice.
    Way(Region),
    /// Leaving that way.
    Leave,
    /// Going on behind a choice.
    Behind(Node),
    /// Taking back all changes but the first so many.
    Back(usize),
}

impl Walk {
    /// Finds out what each value becomes.
    pub fn find_goals(&mut self, Known { g, values, .. }: Known) {
        fill(&mut self.becomes, g.value_type.len(), Value::NONE);
        for region in g.regions() {
            let node = g.region_node[region.index()];
            if node.is_none() || !values.ends(region) {
                continue;
            }
            let results = &g.results(region)[usize::from(g.op(node) == Op::Theta)..];
            for (at, output) in values.own_outputs(g, node) {
                if let Some(result) = values.kept(results[at]) {
                    self.becomes[result.index()] = output;
                }
            }
        }
    }

    /// Goes through the whole function and has the row find a place for each value that it wants.
    pub fn go<R: Row>(&mut self, known: Known, row: &mut R) {
        self.places.restart(R::COUNT);
        row.put_parameters(known, &mut self.places);
        self.open.push(Step::From(known.values.first(GraphRef::ROOT)));
        while let Some(step) = self.open.pop() {
            match step {
                Step::From(node) => self.nodes(known, row, node),
                Step::Way(way) => self.way(known, row, way),
                Step::Leave => self.places.leave(|value, place| row.place_of(value) == Some(place)),
                Step::Behind(node) => self.behind(known, row, node),
                Step::Back(changes) => self.take_back(row, changes),
            }
        }
    }

    /// Goes on in a region from this node on, as far as the next one with something inside of it.
    fn nodes<R: Row>(&mut self, known: Known, row: &mut R, mut node: Node) {
        while !node.is_none() {
            let goes_inside = match known.g.op(node) {
                Op::Gamma => self.choice(known, row, node),
                Op::Theta => self.repetition(known, row, node),
                _ => self.plain(known, row, node),
            };
            if goes_inside {
                return;
            }
            node = known.values.next(node);
        }
    }

    fn plain<R: Row>(&mut self, known: Known, row: &mut R, node: Node) -> bool {
        let Known { g, order, values, .. } = known;
        for output in g.outputs(node).filter(|output| values.is_read(*output)) {
            if row.wants(known, output) {
                let near = |row: &R, _: &mut Places| row.place_of(values.kept(*g.inputs(node).first()?)?);
                let wish = Wish { becomes: self.becomes[output.index()], near };
                row.put(known, output, order.behind(node), &mut self.places, wish);
            }
        }
        false
    }

    /// Finds the places for what a choice gives, and tells whether its ways are still to be gone through.
    fn choice<R: Row>(&mut self, known: Known, row: &mut R, node: Node) -> bool {
        let Known { g, order, values, lives, .. } = known;
        let behind = order.behind(node);
        let has_code = |way: &Region| {
            let first = values.first(*way);
            !first.is_none() && g.op(first) != Op::Abort
        };
        let goes_inside = g.regions_of(node).any(|way| has_code(&way));
        let before = self.places.changes();
        for (at, output) in values.own_outputs(g, node).filter(|(_, output)| values.is_read(*output)) {
            if row.wants(known, output) {
                // If a way hands on a value as it is, the result can stay where that value was.
                let near = |row: &R, places: &mut Places| {
                    let ways = g.regions_of(node).filter(|way| values.ends(*way));
                    let mut handed_on = ways.filter_map(|way| row.place_of(values.kept(g.results(way)[at])?));
                    handed_on.find(|place| places.is_free(lives, *place, behind))
                };
                let wish = Wish { becomes: self.becomes[output.index()], near };
                row.put(known, output, behind, &mut self.places, wish);
            }
        }
        if goes_inside {
            // In the ways, the places of what the choice gives are free.
            self.take_back(row, before);
            self.open.push(Step::Behind(node));
            for way in g.regions_of(node).rev().filter(has_code) {
                self.open.extend([Step::Leave, Step::Way(way)]);
            }
        }
        goes_inside
    }

    fn way(&mut self, known: Known, row: &mut impl Row, way: Region) {
        let Known { g, order, values, .. } = known;
        self.places.enter(order.places(way), order.behind(g.region_node[way.index()]));
        self.nodes(known, row, values.first(way));
    }

    fn behind(&mut self, known: Known, row: &mut impl Row, node: Node) {
        let Known { g, values, lives, .. } = known;
        for (_, value) in values.own_outputs(g, node).filter(|(_, output)| values.is_read(*output)) {
            if let Some(place) = row.place_of(value) {
                self.places.set(place, value, lives.end(value));
            }
        }
        self.nodes(known, row, values.next(node));
    }

    /// Finds the places for the variables of a loop, and tells whether its body is still to be gone through.
    fn repetition<R: Row>(&mut self, known: Known, row: &mut R, node: Node) -> bool {
        let Known { g, order, values, lives, .. } = known;
        let begin = order.node(node) + 1;
        for (at, variable) in values.own_outputs(g, node).filter(|(_, variable)| values.is_read(*variable)) {
            if row.wants(known, variable) {
                let near = |row: &R, _: &mut Places| row.place_of(values.kept(g.inputs(node)[at])?);
                let wish = Wish { becomes: self.becomes[variable.index()], near };
                row.put(known, variable, begin, &mut self.places, wish);
            }
        }
        let body = g.body(node);
        if values.first(body).is_none() {
            return false;
        }
        let before = self.places.changes();
        for place in 0..self.places.len() {
            let Held { value, until, .. } = self.places.held(lives, place);
            if until <= begin {
                continue;
            }
            let until = match g.def(value) {
                // A round ends by giving the loop's own variables something new.
                Def::Output(maker, _) if maker == node => lives.end_in(value, order.places(body)),
                // Everything else is needed again in the next round.
                _ => Held::ALWAYS,
            };
            self.places.set(place, value, until);
        }
        self.open.extend([Step::From(values.next(node)), Step::Back(before), Step::From(values.first(body))]);
        true
    }

    fn take_back(&mut self, row: &impl Row, changes: usize) {
        self.places.take_back(changes, |value, place| row.place_of(value) == Some(place));
    }
}
