//! What can hold at each place of a function, worked out along the ways that its code can take.

use std::mem;

use ori_graph::{GraphRef, NONE};

/// How many things are looked at together: one for each bit of a number.
pub const TOGETHER: usize = 64;

/// What a piece of code does to things that can hold or not.
#[derive(Clone, Copy, Default)]
pub struct Change {
    /// What does not hold behind it, unless it gives that.
    pub takes: u64,
    /// What holds behind it, whatever was before.
    pub gives: u64,
}

impl Change {
    /// What holds behind it, if this holds before.
    pub fn of(self, held: u64) -> u64 {
        held & !self.takes | self.gives
    }

    /// What it does together with the piece of code that follows.
    pub fn then(self, next: Change) -> Change {
        Change { takes: self.takes | next.takes, gives: next.of(self.gives) }
    }
}

/// For each stretch, what can hold where it begins: whatever can hold at the end of one of those that lead there.
/// `changes` says for each what it does.
pub fn forward(graph: &GraphRef, changes: &[Change]) -> Vec<u64> {
    let mut held = vec![0; changes.len()];
    while graph.ways().fold(false, |grown, (from, to)| {
        let from = from as usize;
        let more = changes[from].of(held[from]);
        grown | (to != NONE && grow(&mut held, to, more))
    }) {}
    held
}

/// For each stretch, what can hold where it ends, seen from behind: whatever can hold at the beginning of one of those
/// that it leads to. `changes` says for each what it does to what holds behind it.
pub fn backward(graph: &GraphRef, changes: &[Change]) -> Vec<u64> {
    let mut held = vec![0; changes.len()];
    while graph.ways().rev().fold(false, |grown, (from, to)| {
        grown
            | (to != NONE && {
                let more = changes[to as usize].of(held[to as usize]);
                grow(&mut held, from, more)
            })
    }) {}
    held
}

/// Adds to what can hold somewhere, and tells whether that is more than before. It only ever grows, so going over all
/// ways again and again comes to an end: after one round, and one more for each loop inside of another.
fn grow(held: &mut [u64], at: u32, more: u64) -> bool {
    let known = &mut held[at as usize];
    let grown = more & !*known != 0;
    *known |= more;
    grown
}

/// For each stretch, those at the other end of its ways.
pub struct Neighbours {
    /// Where those of each stretch begin in `all`, with one more row for the end.
    first: Vec<u32>,
    all: Vec<u32>,
}

impl Neighbours {
    /// The stretches that lead to each.
    pub fn before(graph: &GraphRef) -> Neighbours {
        Neighbours::new(graph, || graph.ways().filter(|(_, to)| *to != NONE).map(|(from, to)| (to, from)))
    }

    /// The stretches that each leads to, with [`NONE`] where the function ends. Behind a choice they come in the order
    /// of its regions.
    pub fn behind(graph: &GraphRef) -> Neighbours {
        let mut behind = Neighbours::new(graph, || graph.ways());
        for part in behind.first.windows(2) {
            let region = |to: &u32| graph.stretch_region.get(*to as usize).map(|region| region.0);
            behind.all[part[0] as usize..part[1] as usize].sort_unstable_by_key(region);
        }
        behind
    }

    fn new<W: Iterator<Item = (u32, u32)>>(graph: &GraphRef, ways: impl Fn() -> W) -> Neighbours {
        let mut first = vec![0; graph.stretch_region.len() + 1];
        for (stretch, _) in ways() {
            first[stretch as usize] += 1;
        }
        let mut end = 0;
        for rows in &mut first {
            end += *rows;
            *rows = end;
        }
        // Filled from the end of each part, so that afterwards every row says where its part begins.
        let mut all = vec![0; end as usize];
        for (stretch, other) in ways() {
            first[stretch as usize] -= 1;
            all[first[stretch as usize] as usize] = other;
        }
        Neighbours { first, all }
    }

    pub fn of(&self, stretch: u32) -> &[u32] {
        &self.all[self.first[stretch as usize] as usize..self.first[stretch as usize + 1] as usize]
    }

    /// Where each stretch stands in an order in which the code can run, if these are the ones that each leads to. A
    /// stretch stands before those that it leads to, unless the way goes back to the beginning of a loop. Of two sides
    /// of a choice that do not lead to each other, the one with the lower region stands before the other.
    pub fn order(&self) -> Vec<u32> {
        let mut places = vec![NONE; self.first.len() - 1];
        let mut seen = vec![false; places.len()];
        let mut left = places.len() as u32;
        // The stretches that wait for all behind them, each with those that nobody has looked at yet.
        let mut waiting = vec![(0, self.of(0))];
        seen[0] = true;
        while let Some((stretch, behind)) = waiting.last_mut() {
            if let Some((next, others)) = behind.split_last() {
                *behind = others;
                if *next != NONE && !mem::replace(&mut seen[*next as usize], true) {
                    waiting.push((*next, self.of(*next)));
                }
            } else {
                left -= 1;
                places[*stretch as usize] = left;
                waiting.pop();
            }
        }
        places
    }

    /// Whether each stretch lies at the end of a way from this one, or of several ways one after another. That can be
    /// true for the stretch itself, in a loop.
    pub fn all_of(&self, stretch: u32) -> Vec<bool> {
        let mut found = vec![false; self.first.len() - 1];
        let mut open = vec![stretch];
        while let Some(stretch) = open.pop() {
            let is_new = |to: &&u32| **to != NONE && !mem::replace(&mut found[**to as usize], true);
            open.extend(self.of(stretch).iter().filter(is_new));
        }
        found
    }
}
