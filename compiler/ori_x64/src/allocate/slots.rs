//! Hands out slots on the stack, all of one size.

use ori_graph::Value;

use super::Spot;
use super::places::Places;
use super::walk::{Row, Wish};
use crate::known::Known;

pub struct OnStack<'s> {
    of: &'s mut [Option<Spot>],
    /// The size of each slot, in bytes.
    size: u32,
    /// Where the first one begins.
    start: u32,
    /// Where the last one ends.
    pub end: u32,
}

impl<'s> OnStack<'s> {
    pub fn new(of: &'s mut [Option<Spot>], start: u32, size: u32) -> Self {
        OnStack { of, size, start, end: start }
    }
}

impl Row for OnStack<'_> {
    const COUNT: usize = 0;

    fn place_of(&self, value: Value) -> Option<usize> {
        match self.of[value.index()] {
            Some(Spot::Slot(above)) if above >= self.start => Some(((above - self.start) / self.size) as usize),
            _ => None,
        }
    }

    fn wants(&self, known: Known, value: Value) -> bool {
        self.of[value.index()].is_none() && known.width(value) == self.size
    }

    fn put<N>(&mut self, known: Known, value: Value, made: u32, places: &mut Places, wish: Wish<N>)
    where
        N: FnOnce(&Self, &mut Places) -> Option<usize>,
    {
        let lives = known.lives;
        let goal = self.goal(known, wish.becomes, made, places);
        let slot = goal.or_else(|| (wish.near)(self, places).filter(|slot| places.is_free(lives, *slot, made)));
        // The variables of a function have the first slots. As long as others do, they stay free for what the variables
        // become.
        let slot = slot.or_else(|| places.last_free(lives, made)).unwrap_or(places.len());
        places.set(slot, value, lives.end(value));
        let above = self.start + self.size * slot as u32;
        self.of[value.index()] = Some(Spot::Slot(above));
        self.end = self.end.max(above + self.size);
    }

    fn put_parameters(&mut self, known: Known, places: &mut Places) {
        for (_, value) in known.parameters() {
            if self.wants(known, value) {
                self.put(known, value, 0, places, Wish { becomes: Value::NONE, near: |_: &Self, _: &mut Places| None });
            }
        }
    }
}
