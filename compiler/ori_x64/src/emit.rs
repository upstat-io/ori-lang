//! Turns a graph into instructions.
//!
//! What a region gives goes straight to where it is wanted in the end. If a choice is the last thing in its region, its
//! ways hand their results to whatever the region itself hands them to. And if a way already says which way the next
//! choice goes, or whether a loop goes round again, the program jumps there without asking.
//!
//! No step goes into a region by calling itself: what is still to be written waits in a list. So regions can lie inside
//! each other as deeply as a program likes.

mod moves;
mod numbers;

use ori_graph::{GraphRef, Node, Op, Region, TypeKind, Value};

use crate::allocate::{Spot, Spots};
use crate::asm::{Alu, Assembler, Condition, Place, Reg, RegisterSet};
use crate::convention::{ARGUMENTS, RESULT, takes_place};
use crate::known::Known;
use crate::layout::Label;
use crate::rows::fill;
use crate::values::{What, returns};
use moves::{Move, Use};

/// What an instruction or a move reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Operand {
    Nothing,
    Undefined,
    Number(i64),
    At(Place),
    /// The answer of this node, which the processor's flags hold or are going to hold.
    Flags(Node),
}

/// Notes about what is being written. Only their memory lasts from one function to the next.
#[derive(Default)]
pub struct Notes {
    /// By node: the place behind it, once something jumps there.
    behind: Vec<Option<Label>>,
    /// By region: its beginning, once something jumps there.
    entry: Vec<Option<Label>>,
    /// By value: what it is where the program is about to go on, although it is not in its place yet.
    given: Vec<Option<Operand>>,
    /// The values for which that holds.
    left: Vec<(Value, Operand)>,
    /// What is still to be written, the next step last.
    open: Vec<Step>,
    /// Ways that end the program. Their code comes last, out of the way of the rest.
    rare: Vec<Region>,
    /// Moves that are being collected.
    moves: Vec<Move>,
    /// By place: what these moves do with it.
    uses: Vec<Use>,
}

/// Writes the instructions of a function.
pub fn emit(known: Known, spots: &Spots, notes: &mut Notes, asm: &mut Assembler) {
    let g = known.g;
    fill(&mut notes.behind, g.node_op.len(), None);
    fill(&mut notes.entry, g.region_node.len(), None);
    // Nothing is given any more when a function is complete.
    let count = notes.given.len().max(g.value_type.len());
    notes.given.resize(count, None);
    asm.restart();
    let epilogue = asm.label();
    let frame = Frame::new(known, spots);
    // Nobody uses a place any more when a function is complete.
    let count = notes.uses.len().max(moves::count_places(frame.size));
    notes.uses.resize(count, Use::default());
    let mut emit =
        Emit { known, spots, frame, asm, notes, epilogue, last_flags: None, must_keep_flags: false, is_live: true };
    emit.function();
    asm.finish();
}

/// Through how many choices the program is followed from the end of a region. Whatever comes to the same choice goes on
/// from there in the same way, so in a long row of them it is enough to do that once for all.
const FAR: usize = 16;

/// Something that is still to be written.
#[derive(Clone, Copy)]
enum Step {
    /// A region from this node on. None stands for its end.
    From(Region, Node),
    /// A way of a choice, if anything leads there.
    Way(Region),
    /// The place behind a choice or a loop.
    Behind(Node),
}

/// What a function has on the stack, from the stack pointer upwards: the arguments it passes on, its slots, the
/// registers it restores, the return address, the arguments that did not fit into registers.
struct Frame {
    saved: RegisterSet,
    /// Where the slots begin.
    slots: u32,
    /// In bytes, without the saved registers.
    size: u32,
}

impl Frame {
    fn new(known: Known, spots: &Spots) -> Frame {
        let saved = spots.registers.and(known.registers.kept);
        let passed = spots.passed.map(|count| 8 * count.saturating_sub(ARGUMENTS.len()) as u32);
        let mut size = passed.unwrap_or(0) + spots.slots.next_multiple_of(8);
        // At a call the stack pointer has to be a multiple of 16. The return address counts, too.
        if passed.is_some() && !(8 + 8 * saved.count() as u32 + size).is_multiple_of(16) {
            size += 8;
        }
        Frame { saved, slots: passed.unwrap_or(0), size }
    }

    fn place(&self, spot: Spot) -> Place {
        match spot {
            Spot::Register(register) => Place::Register(register),
            Spot::Slot(above) => Place::Stack(self.slots + above),
        }
    }

    fn is_empty(&self) -> bool {
        self.size == 0 && self.saved.count() == 0
    }

    /// Where an argument lies that did not fit into a register.
    fn incoming(&self, at: usize) -> Place {
        Place::Stack(self.size + 8 * (self.saved.count() + 1 + at) as u32)
    }
}

struct Emit<'e> {
    known: Known<'e>,
    spots: &'e Spots,
    frame: Frame,
    asm: &'e mut Assembler,
    notes: &'e mut Notes,
    epilogue: Label,
    /// Which flags say yes to the question of the last node that leaves its answer there.
    last_flags: Option<Condition>,
    must_keep_flags: bool,
    /// Whether the program can come to where the next instruction goes.
    is_live: bool,
}

impl Emit<'_> {
    fn function(&mut self) {
        self.prologue();
        self.region(GraphRef::ROOT);
        self.asm.bind(self.epilogue);
        self.finish();
        while let Some(way) = self.notes.rare.pop() {
            let entry = self.entry_of(way);
            self.asm.bind(entry);
            self.is_live = true;
            self.region(way);
        }
    }

    fn prologue(&mut self) {
        const PAGE: u32 = 4096;
        for register in self.frame.saved.iter() {
            self.asm.push(register);
        }
        let mut left = self.frame.size;
        // Below the stack lies one page that stops the program when it is touched. No step may jump over it, not even
        // together with the return address of a call that follows.
        while left >= PAGE {
            self.asm.alu_number(Alu::Sub, 8, Place::Register(Reg::RSP), PAGE.into());
            self.asm.alu_number(Alu::Or, 4, Place::Stack(0), 0);
            left -= PAGE;
        }
        if left > 0 {
            self.asm.alu_number(Alu::Sub, 8, Place::Register(Reg::RSP), left.into());
        }

        let known = self.known;
        // In this order, since those from the stack may need the registers in which the others came.
        let mut from_registers = self.new_moves();
        from_registers.extend(known.parameters().filter_map(|(at, value)| {
            let register = ARGUMENTS.get(at)?;
            self.move_of(value, Operand::At(Place::Register(*register)))
        }));
        self.make(from_registers);
        for (at, value) in known.parameters() {
            match at.checked_sub(ARGUMENTS.len()) {
                Some(at) => self.take(value, self.frame.incoming(at)),
                None if known.g.kind_of(value) == TypeKind::Bool => {
                    if let Some(place) = self.place_of(value) {
                        self.take(value, place);
                    }
                }
                // Of a small number in a register everybody fills 32 bits, although the convention does not ask for it.
                None => {}
            }
        }
    }

    /// Moves an argument to its place, and takes no more of it than the calling convention promises.
    fn take(&mut self, value: Value, from: Place) {
        let Some(to) = self.place_of(value) else { return };
        let (number, size) = (self.known.g.number(value), self.known.width(value));
        let work = self.workplace(Some(to), Operand::Nothing, Operand::Nothing);
        if number.size < 4 {
            // Whoever calls need not have filled more bytes than the number has.
            self.asm.extend(4, work, from, number.size, number.kind.is_signed());
        } else {
            self.load(work, Operand::At(from), size);
        }
        self.put(to, work, size);
    }

    /// Gives back what the function has taken, and returns.
    fn finish(&mut self) {
        if self.frame.size > 0 {
            self.asm.alu_number(Alu::Add, 8, Place::Register(Reg::RSP), self.frame.size.into());
        }
        for register in self.frame.saved.iter().rev() {
            self.asm.pop(register);
        }
        self.asm.ret();
    }

    /// Where a value is kept, if it is ever read.
    fn place_of(&self, value: Value) -> Option<Place> {
        self.spots.of(value).map(|spot| self.frame.place(spot))
    }

    fn operand(&self, value: Value) -> Operand {
        let name = match self.known.values.what(value) {
            What::Nothing => return Operand::Nothing,
            What::Undefined => return Operand::Undefined,
            What::Number(number) => return Operand::Number(number),
            What::Kept(name) => name,
        };
        if let Some(given) = self.notes.given[name.index()] {
            return given;
        }
        if let Some(place) = self.place_of(name) {
            return Operand::At(place);
        }
        let node = self.known.values.in_flags(self.known.g, name).expect("a value that is read has a place");
        self.known_answer(node).map_or(Operand::Flags(node), Operand::Number)
    }

    fn entry_of(&mut self, region: Region) -> Label {
        *self.notes.entry[region.index()].get_or_insert_with(|| self.asm.label())
    }

    fn behind(&mut self, node: Node) -> Label {
        *self.notes.behind[node.index()].get_or_insert_with(|| self.asm.label())
    }

    fn jump(&mut self, to: Label) {
        self.asm.jump(to);
        self.is_live = false;
    }

    fn trap(&mut self) {
        self.asm.trap();
        self.is_live = false;
    }

    /// Writes a region with everything inside of it.
    fn region(&mut self, region: Region) {
        self.notes.open.push(Step::From(region, self.known.values.first(region)));
        while let Some(step) = self.notes.open.pop() {
            match step {
                Step::From(region, node) => self.nodes(region, node),
                Step::Way(way) => self.way(way),
                Step::Behind(node) => self.go_on_behind(node),
            }
        }
    }

    fn nodes(&mut self, region: Region, mut node: Node) {
        while !node.is_none() {
            let next = self.known.values.next(node);
            let op = self.known.g.op(node);
            if op.is_structural() {
                self.notes.open.extend([Step::From(region, next), Step::Behind(node)]);
                return if op == Op::Gamma { self.choice(node) } else { self.repetition(node) };
            }
            if self.is_live {
                self.node(node, op);
            }
            node = next;
        }
        if self.is_live {
            self.leave(region);
        }
    }

    fn node(&mut self, node: Node, op: Op) {
        match op {
            Op::Call => self.call(node),
            Op::Abort => self.trap(),
            op if op.is_comparison() => self.answer(node),
            Op::Div | Op::Rem => self.division(node),
            Op::Shl | Op::Shr => self.shift(node),
            Op::Neg | Op::Not => self.negation(node),
            Op::Cast => self.cast(node),
            Op::AddOverflow | Op::SubOverflow | Op::MulOverflow => self.checked(node),
            _ => self.arithmetic(node),
        }
    }

    fn choice(&mut self, node: Node) {
        if self.is_live {
            self.decide(node);
        }
        // What comes before a choice may already have jumped into one of its ways. The last way comes first, right
        // behind the branch.
        self.notes.open.extend(self.known.g.regions_of(node).map(Step::Way));
    }

    fn way(&mut self, way: Region) {
        let Some(entry) = self.notes.entry[way.index()] else { return };
        if self.known.values.ends(way) {
            self.asm.bind(entry);
            self.is_live = true;
            self.notes.open.push(Step::From(way, self.known.values.first(way)));
        } else {
            self.notes.rare.push(way);
        }
    }

    fn go_on_behind(&mut self, node: Node) {
        self.is_live = match self.notes.behind[node.index()] {
            Some(label) => {
                self.asm.bind(label);
                true
            }
            None => false,
        };
    }

    fn way_of(&self, choice: Node, number: usize) -> Region {
        self.known.g.regions_of(choice).nth(number).expect("a choice has a way for each number that it can go by")
    }

    /// Jumps to one of the ways.
    fn decide(&mut self, node: Node) {
        let place = match self.operand(self.known.g.inputs(node)[0]) {
            Operand::Number(number) => {
                let entry = self.entry_of(self.way_of(node, number as usize));
                return self.jump(entry);
            }
            Operand::At(place) => place,
            Operand::Flags(maker) => {
                let when = self.answer_in_flags(maker);
                return self.branch(when, node);
            }
            // Only a program that is wrong already could come here.
            Operand::Undefined | Operand::Nothing => return self.trap(),
        };
        let last = self.known.g.regions_of(node).len() - 1;
        if last == 1 {
            let when = self.is_set(place);
            return self.branch(when, node);
        }
        for number in 0..last {
            self.asm.alu_number(Alu::Compare, 4, place, number as i64);
            let entry = self.entry_of(self.way_of(node, number));
            self.asm.jump_if(Condition::EQUAL, entry);
        }
        let entry = self.entry_of(self.way_of(node, last));
        self.jump(entry);
    }

    /// Jumps to one of two ways.
    fn branch(&mut self, when: Condition, node: Node) {
        let (no, yes) = (self.way_of(node, 0), self.way_of(node, 1));
        let (no_entry, yes_entry) = (self.entry_of(no), self.entry_of(yes));
        // What is rare is jumped to, and what is usual comes next.
        if self.known.values.ends(yes) {
            self.asm.jump_if(when.opposite(), no_entry);
            self.jump(yes_entry);
        } else {
            self.asm.jump_if(when, yes_entry);
            self.jump(no_entry);
        }
    }

    /// Compares a small number with zero, and says which flags mean that it is not zero.
    fn is_set(&mut self, place: Place) -> Condition {
        match place {
            Place::Register(register) => self.asm.test(4, register),
            Place::Stack(_) => self.asm.alu_number(Alu::Compare, 4, place, 0),
        }
        Condition::NOT_EQUAL
    }

    fn repetition(&mut self, node: Node) {
        if !self.is_live {
            return;
        }
        let known = self.known;
        let body = known.g.body(node);
        self.fill_outputs(node, known.g.inputs(node), |own| known.is_read_in(body, own));
        let head = self.entry_of(body);
        self.asm.bind(head);
        self.notes.open.push(Step::From(body, known.values.first(body)));
    }

    /// Moves something into the places of a node's outputs, as far as they are wanted.
    fn fill_outputs(&mut self, node: Node, from: &[Value], is_wanted: impl Fn(Value) -> bool) {
        let mut moves = self.new_moves();
        let wanted = self.known.values.own_outputs(self.known.g, node).filter(|(_, own)| is_wanted(*own));
        moves.extend(wanted.filter_map(|(at, own)| self.move_of(own, self.operand(from[at]))));
        self.make(moves);
    }

    fn move_of(&self, value: Value, from: Operand) -> Option<Move> {
        self.place_of(value).map(|to| Move { to, from, size: self.known.width(value) })
    }

    /// Goes on from the end of a region, with its results where they are wanted.
    fn leave(&mut self, region: Region) {
        self.go_on_from(region);
        for (value, _) in self.notes.left.drain(..) {
            self.notes.given[value.index()] = None;
        }
    }

    /// Says what values are now, before anything is moved into their places. Nothing has to be said of a value that is
    /// already in its place.
    fn give(&mut self, values: impl Iterator<Item = (Value, Value)>) {
        let first = self.notes.left.len();
        for (value, given) in values.filter(|(value, given)| value != given) {
            let given = self.operand(given);
            if self.place_of(value).map(Operand::At) != Some(given) {
                self.notes.left.push((value, given));
            }
        }
        // Not before all of them are known, since a loop can give one of its variables to another.
        for (value, given) in &self.notes.left[first..] {
            self.notes.given[value.index()] = Some(*given);
        }
    }

    /// Finds out where the program goes from the end of a region, and jumps there.
    ///
    /// It passes everything in which nothing happens. The end of a region may be that of the one around it as well. And
    /// the way it comes from may say already which way the next choice goes. Only then is anything moved, and only what
    /// is still needed from there on.
    fn go_on_from(&mut self, mut region: Region) {
        let known = self.known;
        let Known { g, values, .. } = known;
        let mut passed = 0;
        // The node that was left last, or the one after it together with the way that it goes.
        let (node, way) = loop {
            let exit = values.exit(region);
            if exit != region {
                self.give(values.read_at_end(exit).iter().copied().zip(values.given(region).iter().copied()));
            }
            let node = g.region_node[exit.index()];
            if node.is_none() {
                return self.give_back();
            }
            let mut results = g.results(exit);
            if g.op(node) == Op::Theta {
                let again = self.operand(results[0]);
                if again != Operand::Number(0) {
                    return self.go_round(node, exit, again);
                }
                results = &results[1..];
            }
            self.give(values.own_outputs(g, node).map(|(at, own)| (own, results[at])));
            let next = values.next(node);
            if next.is_none() {
                region = g.node_region[node.index()];
                continue;
            }
            if g.op(next) != Op::Gamma {
                break (node, None);
            }
            let way = match self.operand(g.inputs(next)[0]) {
                Operand::Number(number) => self.way_of(next, number as usize),
                Operand::Undefined => return self.trap(),
                _ => break (node, None),
            };
            if passed == FAR || !values.first(way).is_none() {
                break (next, Some(way));
            }
            passed += 1;
            region = way;
        };
        let around = g.node_region[node.index()];
        let is_needed = |value: Value| {
            g.home(value) == around
                && (known.is_read_after(node, value) || way.is_some_and(|way| known.is_read_in(way, value)))
        };
        let mut moves = self.new_moves();
        let needed = self.notes.left.iter().filter(|(value, _)| is_needed(*value));
        moves.extend(needed.filter_map(|(value, from)| self.move_of(*value, *from)));
        self.make(moves);
        let to = match way {
            Some(way) => self.entry_of(way),
            None => self.behind(node),
        };
        self.jump(to);
    }

    /// Ends a round of a loop that goes round again, or may do so.
    fn go_round(&mut self, node: Node, body: Region, again: Operand) {
        let when = match again {
            Operand::Number(_) => None,
            Operand::At(place) => Some(self.is_set(place)),
            Operand::Flags(maker) => Some(self.answer_in_flags(maker)),
            Operand::Undefined | Operand::Nothing => return self.trap(),
        };
        // What the next round starts with and what comes out of the loop has the same place.
        let known = self.known;
        let is_wanted = |own| known.is_read_in(body, own) || when.is_some() && known.is_read_after(node, own);
        self.must_keep_flags = when.is_some();
        self.fill_outputs(node, &known.g.results(body)[1..], is_wanted);
        self.must_keep_flags = false;
        let head = self.entry_of(body);
        let Some(when) = when else { return self.jump(head) };
        self.asm.jump_if(when, head);
        let behind = self.behind(node);
        self.jump(behind);
    }

    /// Returns from the function.
    fn give_back(&mut self) {
        let result = self.known.g.results(GraphRef::ROOT)[0];
        let from = self.operand(result);
        let mut moves = self.new_moves();
        moves.push(Move { to: Place::Register(RESULT), from, size: self.known.width(result) });
        self.make(moves);
        if self.frame.is_empty() {
            self.asm.ret();
            self.is_live = false;
        } else {
            self.jump(self.epilogue);
        }
    }

    fn call(&mut self, node: Node) {
        let g = self.known.g;
        let inputs = g.inputs(node);
        let arguments = || inputs.iter().copied().filter(|value| takes_place(g.kind_of(*value))).enumerate();
        // In this order, since moves on the stack may need a register that belongs to an argument.
        let mut to_stack = self.new_moves();
        to_stack.extend(arguments().skip(ARGUMENTS.len()).map(|(at, value)| {
            let to = Place::Stack(8 * (at - ARGUMENTS.len()) as u32);
            Move { to, from: self.operand(value), size: self.known.width(value) }
        }));
        self.make(to_stack);
        let mut to_registers = self.new_moves();
        to_registers.extend(arguments().zip(ARGUMENTS).map(|((_, value), register)| Move {
            to: Place::Register(register),
            from: self.operand(value),
            size: self.known.width(value),
        }));
        self.make(to_registers);
        self.asm.call(g.type_name[g.type_of(inputs[0]).index()]);

        if !returns(g, node) {
            return self.trap();
        }
        let result = g.output(node, 0);
        if let Some(to) = self.place_of(result) {
            // Who is called need not have extended a small number.
            self.normalize(RESULT, g.number(result));
            self.put(to, RESULT, self.known.width(result));
        }
    }
}
