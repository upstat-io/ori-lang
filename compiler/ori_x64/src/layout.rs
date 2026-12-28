//! Brings code and jumps into their final order and size.

use ori_graph::Text;

use crate::asm::{Assembler, Condition};
use crate::rows::fill;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Label(pub u32);

impl Label {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// How the program goes on from the end of a block.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Leave {
    /// With the next one.
    Next,
    To(Label),
    /// To the first label if the condition holds. Otherwise to the second one, or with the next block if there is none.
    When(Condition, Label, Option<Label>),
    /// It never goes on.
    Never,
}

/// Instructions that always run one after another, from the first to the last.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Block {
    /// Where its instructions begin and end among all that were written.
    pub start: u32,
    pub end: u32,
    pub leave: Leave,
}

impl Block {
    /// Whether nothing happens in it but that it leads to another one.
    fn is_empty(&self) -> bool {
        self.start == self.end && matches!(self.leave, Leave::Next | Leave::To(_))
    }
}

/// Memory for the machine code of a function.
#[derive(Default)]
pub struct Code {
    bytes: Vec<u8>,
    calls: Vec<(u32, Text)>,
}

/// The machine code of a function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Function<'c> {
    pub bytes: &'c [u8],
    /// Where the address of a function that is called has to be filled in: four bytes, counted from behind them.
    pub calls: &'c [(u32, Text)],
}

impl Code {
    pub fn view(&self) -> Function<'_> {
        Function { bytes: &self.bytes, calls: &self.calls }
    }
}

/// A jump at the end of a block, to the beginning of another one.
#[derive(Clone, Copy)]
struct Jump {
    when: Option<Condition>,
    to: u32,
    is_long: bool,
}

impl Jump {
    fn size(&self) -> u32 {
        match (self.is_long, self.when) {
            (false, _) => 2,
            (true, None) => 5,
            (true, Some(_)) => 6,
        }
    }
}

/// A block that stays, with its jumps.
#[derive(Clone, Copy)]
struct Placed {
    block: u32,
    jumps: [Option<Jump>; 2],
}

/// Arranges the code of one function after another, in the same memory.
#[derive(Default)]
pub struct Layout {
    /// By block: the one where the program really comes to from its beginning, past all that only lead on.
    goals: Vec<u32>,
    path: Vec<u32>,
    /// By block: whether the program can come to it.
    is_reached: Vec<bool>,
    open: Vec<u32>,
    kept: Vec<Placed>,
    /// By block: where it begins.
    places: Vec<u32>,
}

/// What stands in [`Layout::goals`] as long as nothing is known yet.
const UNKNOWN: u32 = u32::MAX;

impl Layout {
    /// Puts the function that the assembler has written into the place of the one before.
    pub fn arrange(&mut self, asm: &Assembler, code: &mut Code) {
        self.find_goals(asm);
        self.find_reached(asm);
        self.choose_jumps(asm);
        self.find_sizes(asm);
        self.write(asm, code);
    }

    fn find_goals(&mut self, asm: &Assembler) {
        fill(&mut self.goals, asm.blocks.len(), UNKNOWN);
        for block in 0..asm.blocks.len() as u32 {
            let mut at = block;
            // Blocks that only lead to each other in a circle end at the one where it was entered.
            while self.goals[at as usize] == UNKNOWN {
                // For now it is its own goal, so nobody goes round twice.
                self.goals[at as usize] = at;
                match asm.blocks[at as usize] {
                    from if !from.is_empty() => break,
                    Block { leave: Leave::To(label), .. } => {
                        self.path.push(at);
                        at = asm.labels[label.index()];
                    }
                    _ => {
                        self.path.push(at);
                        at += 1;
                    }
                }
            }
            let goal = self.goals[at as usize];
            self.path.drain(..).for_each(|passed| self.goals[passed as usize] = goal);
        }
    }

    fn goal_of(&self, asm: &Assembler, label: Label) -> u32 {
        self.goals[asm.labels[label.index()] as usize]
    }

    /// Where the program goes from the end of a block: first if a condition holds, and then in any other case.
    fn ways(&self, asm: &Assembler, block: u32) -> (Option<(Condition, u32)>, Option<u32>) {
        let next = || self.goals[block as usize + 1];
        match asm.blocks[block as usize].leave {
            Leave::Next => (None, Some(next())),
            Leave::To(label) => (None, Some(self.goal_of(asm, label))),
            Leave::When(when, yes, no) => {
                let (yes, no) = (self.goal_of(asm, yes), no.map_or_else(next, |no| self.goal_of(asm, no)));
                ((yes != no).then_some((when, yes)), Some(no))
            }
            Leave::Never => (None, None),
        }
    }

    fn find_reached(&mut self, asm: &Assembler) {
        fill(&mut self.is_reached, asm.blocks.len(), false);
        // The function begins with its first block, even if that only leads to another one.
        self.is_reached[0] = true;
        self.open.push(0);
        while let Some(block) = self.open.pop() {
            let (yes, no) = self.ways(asm, block);
            for to in yes.map(|(_, to)| to).into_iter().chain(no) {
                if !std::mem::replace(&mut self.is_reached[to as usize], true) {
                    self.open.push(to);
                }
            }
        }
    }

    /// Decides which jumps are needed, now that it is known which block follows each one.
    fn choose_jumps(&mut self, asm: &Assembler) {
        self.kept.clear();
        let jump = |when, to| Some(Jump { when, to, is_long: false });
        let mut next = None;
        for block in (0..asm.blocks.len() as u32).rev().filter(|block| self.is_reached[*block as usize]) {
            let jumps = match self.ways(asm, block) {
                (_, None) => [None, None],
                (Some((when, yes)), Some(no)) if Some(no) == next => [jump(Some(when), yes), None],
                // Instead of jumping over a jump, the opposite question does for both.
                (Some((when, yes)), Some(no)) if Some(yes) == next => [jump(Some(when.opposite()), no), None],
                (Some((when, yes)), Some(no)) => [jump(Some(when), yes), jump(None, no)],
                (None, no) if no == next => [None, None],
                (None, Some(no)) => [None, jump(None, no)],
            };
            self.kept.push(Placed { block, jumps });
            next = Some(block);
        }
        self.kept.reverse();
    }

    /// Finds the size of every jump, and with it the place of everything. Jumps only ever grow, so this ends.
    fn find_sizes(&mut self, asm: &Assembler) {
        fill(&mut self.places, asm.blocks.len(), 0);
        loop {
            let mut at = 0;
            for Placed { block, jumps } in &self.kept {
                self.places[*block as usize] = at;
                at += length(asm, *block) + jumps.iter().flatten().map(Jump::size).sum::<u32>();
            }
            // No jump is longer than the function.
            if at <= i8::MAX as u32 {
                return;
            }
            let mut has_grown = false;
            for Placed { block, jumps } in &mut self.kept {
                let mut at = self.places[*block as usize] + length(asm, *block);
                for jump in jumps.iter_mut().flatten() {
                    at += jump.size();
                    if !jump.is_long && i8::try_from(distance(at, self.places[jump.to as usize])).is_err() {
                        jump.is_long = true;
                        has_grown = true;
                    }
                }
            }
            if !has_grown {
                return;
            }
        }
    }

    fn write(&self, asm: &Assembler, code: &mut Code) {
        code.bytes.clear();
        code.calls.clear();
        let mut call = 0;
        for Placed { block, jumps } in &self.kept {
            let Block { start: from, end, .. } = asm.blocks[*block as usize];
            let here = code.bytes.len() as u32;
            code.bytes.extend_from_slice(&asm.bytes[from as usize..end as usize]);

            call += asm.calls[call..].iter().take_while(|(at, _)| *at < from).count();
            for (at, symbol) in asm.calls[call..].iter().take_while(|(at, _)| *at < end) {
                code.calls.push((here + at - from, *symbol));
                call += 1;
            }
            for jump in jumps.iter().flatten() {
                let behind = code.bytes.len() as u32 + jump.size();
                let distance = distance(behind, self.places[jump.to as usize]);
                match (jump.is_long, jump.when) {
                    (false, None) => code.bytes.push(0xEB),
                    (false, Some(when)) => code.bytes.push(0x70 | when.0),
                    (true, None) => code.bytes.push(0xE9),
                    (true, Some(when)) => code.bytes.extend_from_slice(&[0x0F, 0x80 | when.0]),
                }
                let length = if jump.is_long { 4 } else { 1 };
                code.bytes.extend_from_slice(&distance.to_le_bytes()[..length]);
            }
        }
    }
}

/// How many bytes of a block are not jumps.
fn length(asm: &Assembler, block: u32) -> u32 {
    let Block { start, end, .. } = asm.blocks[block as usize];
    end - start
}

fn distance(from: u32, to: u32) -> i32 {
    to.wrapping_sub(from) as i32
}
