//! Moves that happen at the same time.

use super::{Emit, Operand};
use crate::asm::{Place, Reg, fits_i32};

#[derive(Clone, Copy, Debug)]
pub(super) struct Move {
    pub to: Place,
    pub from: Operand,
    pub size: u32,
}

/// What the moves that are being made still have to do with a place.
#[derive(Clone, Copy, Default)]
pub(super) struct Use {
    /// How many of them read it.
    readers: u32,
    /// The number of the one that fills it, counted from 1. 0 if there is none.
    filler: u32,
}

/// How many places there are in a function with so many bytes on the stack.
pub(super) fn count_places(stack: u32) -> usize {
    number_of(Place::Stack(stack))
}

/// Registers come first, and then the stack, where no value is smaller than 4 bytes.
fn number_of(place: Place) -> usize {
    match place {
        Place::Register(register) => register.index(),
        Place::Stack(above) => 16 + above as usize / 4,
    }
}

impl Emit<'_> {
    /// An empty list to collect moves in.
    pub(super) fn new_moves(&mut self) -> Vec<Move> {
        std::mem::take(&mut self.notes.moves)
    }

    /// Does all moves as if at once: each reads what was there before any of them. Uses `rax` and, between two places on
    /// the stack, `rcx`.
    pub(super) fn make(&mut self, mut moves: Vec<Move>) {
        moves.retain(|m| match m.from {
            Operand::Nothing | Operand::Undefined => false,
            from => from != Operand::At(m.to),
        });
        for (at, m) in moves.iter().enumerate() {
            self.use_of(m.to).filler = at as u32 + 1;
            if let Operand::At(from) = m.from {
                self.use_of(from).readers += 1;
            }
        }
        // A place can be filled as soon as nobody reads it any more. Whoever reads it last goes on with that.
        for first in 0..moves.len() {
            let mut at = first;
            while moves[at].from != Operand::Nothing && self.use_of(moves[at].to).readers == 0 {
                let ready = moves[at];
                moves[at].from = Operand::Nothing;
                self.copy(ready);
                let Operand::At(from) = ready.from else { break };
                let source = self.use_of(from);
                source.readers -= 1;
                match source.filler {
                    0 => break,
                    filler => at = filler as usize - 1,
                }
            }
        }
        // Only circles are left. What the first place of each one holds waits in a register until the last one takes it.
        for first in 0..moves.len() {
            let mut at = first;
            let start = Operand::At(moves[first].to);
            while let Move { to, from: from @ Operand::At(source), size } = moves[at] {
                if at == first {
                    self.asm.load(8, Reg::RAX, to);
                }
                moves[at].from = Operand::Nothing;
                self.copy(Move {
                    to,
                    from: if from == start { Operand::At(Place::Register(Reg::RAX)) } else { from },
                    size,
                });
                at = self.use_of(source).filler as usize - 1;
            }
        }
        for m in &moves {
            *self.use_of(m.to) = Use::default();
        }
        moves.clear();
        self.notes.moves = moves;
    }

    fn use_of(&mut self, place: Place) -> &mut Use {
        &mut self.notes.uses[number_of(place)]
    }

    fn copy(&mut self, Move { to, from, size }: Move) {
        match (to, from) {
            (Place::Register(to), from) => self.load(to, from, size),
            (Place::Stack(above), Operand::Number(number)) if size == 4 || fits_i32(number) => {
                self.asm.set_stack(size, above, number);
            }
            (Place::Stack(_), Operand::At(Place::Register(from))) => self.asm.store(size, to, from),
            (Place::Stack(_), from) => {
                self.load(Reg::RCX, from, size);
                self.asm.store(size, to, Reg::RCX);
            }
        }
    }

    /// Fills a register.
    pub(super) fn load(&mut self, to: Reg, from: Operand, size: u32) {
        match from {
            Operand::Number(0) if !self.must_keep_flags => self.asm.clear(to),
            Operand::Number(number) => self.asm.set_register(size, to, number),
            Operand::At(place) if place != Place::Register(to) => self.asm.load(size, to, place),
            Operand::At(_) | Operand::Nothing | Operand::Undefined => {}
            Operand::Flags(node) => unreachable!("{node:?} leaves its answer in the flags, for a branch only"),
        }
    }

    /// Puts what a register holds where it belongs.
    pub(super) fn put(&mut self, to: Place, from: Reg, size: u32) {
        if to != Place::Register(from) {
            self.copy(Move { to, from: Operand::At(Place::Register(from)), size });
        }
    }
}
