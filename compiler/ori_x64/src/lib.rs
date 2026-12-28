//! From graphs to x86-64 machine code.
//!
//! There is no form in between: every step adds columns to the graph's nodes and values, and the last one reads them all
//! and writes instructions.
//!
//! 1. [`values`] finds out what each value is while the program runs, and which nodes need no code of their own.
//! 2. [`lives`] finds out how long each value is needed.
//! 3. [`allocate`] gives each value a register or a slot on the stack.
//! 4. [`emit`] writes the instructions, and [`layout`] finds the shortest jumps between them.
//!
//! All steps work in tables that go on to the next function, so that memory is asked for only when a function is larger
//! than all those before it.

mod allocate;
mod asm;
mod convention;
mod emit;
mod known;
mod layout;
mod lives;
mod rows;
mod values;

#[cfg(test)]
mod tests;

use ori_graph::{GraphRef, Order};

pub use asm::{Reg, RegisterSet};
pub use convention::Registers;
pub use layout::Function;

/// Makes machine code of one function after another, in the same memory.
#[derive(Default)]
pub struct Generator {
    registers: Registers,
    order: Order,
    values: values::Values,
    lives: lives::Lives,
    spots: allocate::Spots,
    notes: emit::Notes,
    asm: asm::Assembler,
    layout: layout::Layout,
    code: layout::Code,
}

impl Generator {
    /// A generator that keeps values in these registers only.
    pub fn new(registers: Registers) -> Self {
        Generator { registers, ..Generator::default() }
    }

    /// The machine code of a function. It lies here until the next one comes.
    pub fn compile(&mut self, g: &GraphRef) -> Function<'_> {
        let Generator { registers, order, values, lives, spots, notes, asm, layout, code } = self;
        order.find(g);
        values.find(g, order);
        lives.find(g, order, values);
        let known = known::Known { g, order, values, lives, registers: *registers };
        spots.find(known);
        emit::emit(known, spots, notes, asm);
        layout.arrange(asm, code);
        code.view()
    }
}
