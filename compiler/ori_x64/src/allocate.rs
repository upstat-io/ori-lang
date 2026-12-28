//! Gives every kept value a register or a slot on the stack, for its whole life.
//!
//! The function is gone through in the order in which it runs, once for the registers and then for the slots. A place is
//! free again as soon as nobody needs the value in it any more. If no register is free, whichever value matters least
//! goes without one, and that also holds for the code before. Since a slot can stand wherever a register can, all that
//! is left to do for such values is to find them slots.

mod places;
mod registers;
mod slots;
mod walk;

use ori_graph::{Op, Value};

use crate::asm::{Reg, RegisterSet};
use crate::convention::{ARGUMENTS, takes_place};
use crate::known::Known;
use crate::lives::Weights;
use crate::rows::fill;
use registers::InRegisters;
use slots::OnStack;
use walk::Walk;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spot {
    Register(Reg),
    /// So many bytes behind the place where the slots begin.
    Slot(u32),
}

#[derive(Default)]
pub struct Spots {
    /// By value: where it is kept. Nothing for a value that is never read.
    of: Vec<Option<Spot>>,
    /// How many bytes all slots take together.
    pub slots: u32,
    /// All registers that hold a value at some time.
    pub registers: RegisterSet,
    /// How many arguments the function passes on at most. Nothing if it calls nobody.
    pub passed: Option<usize>,

    /// By value: the register in which a call wants it.
    wanted_in: Vec<Option<Reg>>,
    weights: Weights,
    walk: Walk,
}

impl Spots {
    /// Finds a place for everything in a function, in the memory that others have used before.
    pub fn find(&mut self, known: Known) {
        fill(&mut self.of, known.g.value_type.len(), None);
        self.weights.clear();
        self.find_calls(known);
        self.walk.find_goals(known);

        let mut registers = InRegisters::new(&mut self.of, &self.wanted_in, &mut self.weights);
        self.walk.go(known, &mut registers);
        self.registers = registers.used;
        let left = registers.left;
        self.slots = 0;
        // The larger ones come first, so that each lies at a multiple of its size.
        for size in [8, 4].into_iter().filter(|size| left & size != 0) {
            let mut slots = OnStack::new(&mut self.of, self.slots, size);
            self.walk.go(known, &mut slots);
            self.slots = slots.end;
        }
    }

    pub fn of(&self, value: Value) -> Option<Spot> {
        self.of[value.index()]
    }

    fn find_calls(&mut self, Known { g, values, .. }: Known) {
        fill(&mut self.wanted_in, g.value_type.len(), None);
        self.passed = None;
        for node in g.nodes().filter(|node| g.op(*node) == Op::Call) {
            let mut count = 0;
            for value in g.inputs(node).iter().filter(|value| takes_place(g.kind_of(**value))) {
                if let (Some(register), Some(value)) = (ARGUMENTS.get(count), values.kept(*value)) {
                    self.wanted_in[value.index()] = Some(*register);
                }
                count += 1;
            }
            self.passed = self.passed.max(Some(count));
        }
    }
}
