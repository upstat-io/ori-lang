//! Hands out the registers.

use ori_graph::{Def, Value};

use super::Spot;
use super::places::Places;
use super::walk::{Row, Wish};
use crate::asm::{Reg, RegisterSet};
use crate::convention::ARGUMENTS;
use crate::known::Known;
use crate::lives::Weights;

pub struct InRegisters<'s> {
    of: &'s mut [Option<Spot>],
    /// By value: the register in which a call wants it.
    wanted_in: &'s [Option<Reg>],
    weights: &'s mut Weights,
    /// All registers that hold a value at some time.
    pub used: RegisterSet,
    /// The sizes of all values that go without a register, put together. Each is another bit.
    pub left: u32,
}

impl<'s> InRegisters<'s> {
    pub fn new(of: &'s mut [Option<Spot>], wanted_in: &'s [Option<Reg>], weights: &'s mut Weights) -> Self {
        InRegisters { of, wanted_in, weights, used: RegisterSet::default(), left: 0 }
    }

    /// Whether a value that is there from `made` on should lie on the stack, as what it becomes lies there. It is made
    /// right in that place then, if nobody needs what the place holds until then.
    fn belongs_on_stack(&self, Known { g, order, lives, .. }: Known, made: u32, becomes: Value) -> bool {
        if becomes.is_none() || self.of[becomes.index()].is_some() {
            return false;
        }
        let Def::Output(node, _) = g.def(becomes) else { return false };
        // Whatever is there before the node has got its place before the outputs of the node have.
        order.node(node) + 1 < made && !lives.is_read(becomes, made, order.behind(node) - 1)
    }

    /// The register among these whose value matters least, if that is less than another one matters.
    fn least(
        &mut self,
        known: Known,
        some: impl Iterator<Item = Reg>,
        places: &mut Places,
        than: Value,
    ) -> Option<Reg> {
        self.weights.find(known.g, known.order, known.values);
        let weighed =
            some.map(|register| (self.weights.of(places.held(known.lives, register.index()).value), register));
        weighed
            .min_by_key(|(weight, _)| *weight)
            .filter(|(weight, _)| *weight < self.weights.of(than))
            .map(|least| least.1)
    }
}

impl Row for InRegisters<'_> {
    const COUNT: usize = 16;

    fn place_of(&self, value: Value) -> Option<usize> {
        match self.of[value.index()] {
            Some(Spot::Register(register)) => Some(register.index()),
            _ => None,
        }
    }

    fn wants(&self, _: Known, _: Value) -> bool {
        true
    }

    fn put<N>(&mut self, known: Known, value: Value, made: u32, places: &mut Places, wish: Wish<N>)
    where
        N: FnOnce(&Self, &mut Places) -> Option<usize>,
    {
        if self.belongs_on_stack(known, made, wish.becomes) {
            self.left |= known.width(value);
            return;
        }
        let kept = known.registers.kept;
        let lost = if known.survives_call(value, made) { RegisterSet::default() } else { known.registers.lost };
        let lives = known.lives;
        let fits = |place: usize| Some(Reg(place as u8)).filter(|register| lost.with(kept).contains(*register));
        let goal = self.goal(known, wish.becomes, made, places).and_then(fits);
        let register = goal.or_else(|| {
            let near = (wish.near)(self, places).and_then(fits);
            let wanted = self.wanted_in[value.index()].filter(|register| lost.with(kept).contains(*register));
            let mut all = near.into_iter().chain(wanted).chain(lost.iter()).chain(kept.iter());
            all.find(|register| places.is_free(lives, register.index(), made))
        });
        if register.is_none() && known.is_passed_on(value) {
            self.of[value.index()] = Some(Spot::Register(Reg::RAX));
            return;
        }
        let Some(register) = register.or_else(|| self.least(known, lost.iter().chain(kept.iter()), places, value))
        else {
            self.left |= known.width(value);
            return;
        };
        if !places.is_free(lives, register.index(), made) {
            let loser = places.held(lives, register.index()).value;
            self.of[loser.index()] = None;
            self.left |= known.width(loser);
        }
        places.set(register.index(), value, lives.end(value));
        self.of[value.index()] = Some(Spot::Register(register));
        self.used.insert(register);
    }

    /// Parameters stay in the registers they come in, where that is possible. Those that can do that go first.
    fn put_parameters(&mut self, known: Known, places: &mut Places) {
        for is_first in [true, false] {
            for (at, value) in known.parameters() {
                let register = ARGUMENTS.get(at);
                let can_stay = register.is_some_and(|register| known.registers.lost.contains(*register))
                    && !known.survives_call(value, 0);
                if can_stay == is_first {
                    let near = |_: &Self, _: &mut Places| register.map(|register| register.index());
                    self.put(known, value, 0, places, Wish { becomes: Value::NONE, near });
                }
            }
        }
    }
}
