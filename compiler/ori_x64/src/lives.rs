//! How long each value is needed.

use ori_graph::{Def, GraphRef, Op, Order, Places, Region, Value};

use crate::rows::fill;
use crate::values::{Values, returns};

/// Where one value is read.
#[derive(Clone, Copy)]
pub struct Reads<'l> {
    /// The places in the function's order, from the first to the last.
    pub places: &'l [u32],
    /// The number of the first one among the reads of all values.
    pub first: usize,
}

impl Reads<'_> {
    /// How many of them come before a place.
    pub fn before(self, place: u32) -> usize {
        self.places.partition_point(|read| *read < place)
    }

    /// The first place behind the last one of so many, if that lies in this part of the function, and 0 otherwise.
    pub fn end(self, count: usize, part: Places) -> u32 {
        self.places[..count].last().filter(|last| part.first <= **last).map_or(0, |last| last + 1)
    }
}

/// Where in the function's order each value is read, and which calls lie before that.
#[derive(Default)]
pub struct Lives {
    /// The places where values are read: value after value, and for each one from the first to the last.
    places: Vec<u32>,
    /// By value: where its places end. They begin where those of the value before it end.
    ends: Vec<u32>,
    /// By value: the first place behind the last call that the program may have come from when it reads the value. 0 if
    /// there is none.
    call: Vec<u32>,
    /// By region: the same for its beginning.
    at_start: Vec<u32>,
}

impl Lives {
    /// Finds out all of it for a function, in the memory that others have used before.
    pub fn find(&mut self, g: &GraphRef, order: &Order, values: &Values) {
        self.make_room(values.counts());
        fill(&mut self.at_start, g.region_node.len(), 0);
        for region in g.regions() {
            let mut call = self.at_start[region.index()];
            for node in g.nodes_in(region) {
                let place = order.node(node);
                values.reads(node).iter().for_each(|name| self.note(*name, place, call));
                match g.op(node) {
                    Op::Call if returns(g, node) => call = place + 1,
                    op if op.is_structural() => {
                        let mut goes_on = false;
                        for inside in g.regions_of(node) {
                            let has_call = values.has_call(inside);
                            // In a loop, it may have come from a call further down in the round before.
                            let is_behind = op == Op::Theta && has_call;
                            self.at_start[inside.index()] = if is_behind { place + 1 } else { call };
                            goes_on |= has_call && values.ends(inside);
                        }
                        if goes_on {
                            call = place + 1;
                        }
                    }
                    _ => {}
                }
            }
            values.read_at_end(region).iter().for_each(|name| self.note(*name, order.end(region), call));
        }
        self.sort();
    }

    /// Gives each value as many rows as it has reads. Until they are filled, each list ends where it begins.
    fn make_room(&mut self, counts: &[u32]) {
        self.ends.clear();
        let mut before = 0;
        for count in counts {
            self.ends.push(before);
            before += count;
        }
        fill(&mut self.places, before as usize, 0);
        fill(&mut self.call, counts.len(), 0);
    }

    fn note(&mut self, value: Value, place: u32, call: u32) {
        let end = &mut self.ends[value.index()];
        self.places[*end as usize] = place;
        *end += 1;
        let last = &mut self.call[value.index()];
        *last = call.max(*last);
    }

    /// Regions are gone through from the outside in, so what is read inside of a node stands behind what is read after it.
    fn sort(&mut self) {
        let mut start = 0;
        for end in &self.ends {
            let places = &mut self.places[start..*end as usize];
            if !places.is_sorted() {
                places.sort_unstable();
            }
            start = *end as usize;
        }
    }

    pub fn reads(&self, value: Value) -> Reads<'_> {
        let first = if value.0 == 0 { 0 } else { self.ends[value.index() - 1] as usize };
        Reads { places: &self.places[first..self.ends[value.index()] as usize], first }
    }

    /// Whether a value is read between two places, with both of them.
    pub fn is_read(&self, value: Value, from: u32, to: u32) -> bool {
        self.end_in(value, Places { first: from, last: to }) > 0
    }

    /// The first place behind the last one where a value is read.
    pub fn end(&self, value: Value) -> u32 {
        self.reads(value).places.last().map_or(0, |last| last + 1)
    }

    /// The first place behind the last one of these where a value is read. 0 if it is read at none of them.
    pub fn end_in(&self, value: Value, places: Places) -> u32 {
        let reads = self.reads(value);
        let is_longer = reads.places.last().is_some_and(|last| places.last < *last);
        reads.end(if is_longer { reads.before(places.last + 1) } else { reads.places.len() }, places)
    }

    /// The first place behind the last call that the program may have come from when it reads the value. 0 if there is
    /// none.
    pub fn call_before(&self, value: Value) -> u32 {
        self.call[value.index()]
    }
}

/// How much it matters where each value is kept. Only a function with more values than registers has to know.
///
/// A variable that changes has several values, one after another, and all of them should have the same place. So each of
/// them weighs as much as all of them together.
#[derive(Default)]
pub struct Weights {
    /// By value: how often it is read and written, with what lies in loops counted several times.
    of: Vec<u64>,
    /// By region: how often it runs, as far as that can be guessed.
    runs: Vec<u64>,
}

impl Weights {
    pub fn clear(&mut self) {
        self.of.clear();
    }

    /// Weighs all values if that has not been done yet.
    pub fn find(&mut self, g: &GraphRef, order: &Order, values: &Values) {
        const ONCE: u64 = 64;
        const ROUNDS: u64 = 8;
        const MOST: u64 = 1 << 40;
        if !self.of.is_empty() {
            return;
        }
        fill(&mut self.of, g.value_type.len(), 0);
        fill(&mut self.runs, g.region_node.len(), ONCE);
        for region in g.regions() {
            let node = g.region_node[region.index()];
            if !node.is_none() {
                let around = self.runs[g.node_region[node.index()].index()];
                self.runs[region.index()] = match g.op(node) {
                    Op::Theta => (around * ROUNDS).min(MOST),
                    // A way that ends the program is taken once at most.
                    _ if !values.ends(region) => 1,
                    _ => around,
                };
            }
            let runs = self.runs[region.index()];
            let mut count = |value: Value| {
                let weight = &mut self.of[value.index()];
                *weight = weight.saturating_add(runs);
            };
            for node in g.nodes_in(region) {
                g.outputs(node).filter_map(|output| values.kept(output)).for_each(&mut count);
                values.reads(node).iter().copied().for_each(&mut count);
            }
            values.read_at_end(region).iter().copied().for_each(&mut count);
        }
        for region in g.regions().rev() {
            for (result, output) in become_inside(g, order, values, region) {
                self.of[output.index()] = self.of[output.index()].saturating_add(self.of[result.index()]);
            }
        }
        for region in g.regions() {
            for (result, output) in become_inside(g, order, values, region) {
                self.of[result.index()] = self.of[output.index()];
            }
        }
    }

    pub fn of(&self, value: Value) -> u64 {
        self.of[value.index()]
    }
}

/// The values that are made inside of a choice or a loop and that this region of it gives, each with the output that it
/// becomes.
fn become_inside(g: &GraphRef, order: &Order, values: &Values, region: Region) -> impl Iterator<Item = (Value, Value)> {
    let node = Some(g.region_node[region.index()]).filter(|node| !node.is_none() && values.ends(region));
    node.into_iter().flat_map(move |node| {
        let results = &g.results(region)[usize::from(g.op(node) == Op::Theta)..];
        values.own_outputs(g, node).filter_map(move |(at, output)| {
            let result = values.kept(results[at])?;
            let Def::Output(maker, _) = g.def(result) else { return None };
            (order.node(node) < order.node(maker)).then_some((result, output))
        })
    })
}
