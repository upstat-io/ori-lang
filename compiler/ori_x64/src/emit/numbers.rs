//! Arithmetic, comparisons and conversions.
//!
//! A number of 8 or 16 bits is always extended to 32 bits, the way its own type does it. So it can be compared, divided
//! and widened like any other, and only what can grow beyond its size has to be extended again.

use ori_eval::compute;
use ori_graph::{Node, Number, Op, TypeKind, Value};

use super::{Emit, Operand};
use crate::asm::{Alu, Condition, Place, Reg, Shift, Unary, fits_i32};
use crate::values::Role;

impl Emit<'_> {
    fn read(&self, value: Value) -> Operand {
        match self.operand(value) {
            // Any number will do.
            Operand::Undefined => Operand::Number(0),
            operand => operand,
        }
    }

    fn both(&self, node: Node) -> (Operand, Operand) {
        let inputs = self.known.g.inputs(node);
        (self.read(inputs[0]), self.read(inputs[1]))
    }

    /// The two operands of a node that is computed in this place. If they can change places, whichever saves a move
    /// comes first.
    fn ordered(&self, node: Node, home: Place) -> (Operand, Operand) {
        let (a, b) = self.both(node);
        let rank = |operand| match operand {
            Operand::At(place) if place == home => 3,
            // It has to make room for the result.
            Operand::At(Place::Register(Reg::RAX)) => 2,
            Operand::Number(_) => 0,
            _ => 1,
        };
        let is_fixed = matches!(self.known.g.op(node), Op::Sub | Op::SubOverflow);
        if is_fixed || rank(a) >= rank(b) { (a, b) } else { (b, a) }
    }

    /// The register to compute a result in: where it belongs, unless that still holds the second operand.
    pub(super) fn workplace(&self, to: Option<Place>, a: Operand, b: Operand) -> Reg {
        let wanted = to.and_then(|to| if let Place::Register(register) = to { Some(register) } else { None });
        let is_free = |register: &Reg| a == b || b != Operand::At(Place::Register(*register));
        wanted.into_iter().chain([Reg::RAX, Reg::RCX]).find(is_free).expect("the second operand is in one place")
    }

    /// Whether an operand lies on the stack right where the result belongs. Then most instructions can work there.
    fn is_on_stack(&self, to: Option<Place>, a: Operand) -> bool {
        matches!(to, Some(Place::Stack(_))) && to.map(Operand::At) == Some(a)
    }

    /// Extends what is in a register to 32 bits, if the number is smaller than that.
    pub(super) fn normalize(&mut self, register: Reg, number: Number) {
        if number.size < 4 {
            self.asm.extend(4, register, Place::Register(register), number.size, number.kind.is_signed());
        }
    }

    /// An operand as something that an instruction can read. A number goes to `rcx`.
    fn readable(&mut self, operand: Operand, size: u32) -> Place {
        match operand {
            Operand::At(place) => place,
            number => {
                self.load(Reg::RCX, number, size);
                Place::Register(Reg::RCX)
            }
        }
    }

    /// `to = to op b`
    fn alu(&mut self, op: Alu, size: u32, to: Place, b: Operand) {
        match (to, b) {
            (_, Operand::Number(number)) if size < 8 || fits_i32(number) => {
                self.asm.alu_number(op, size, to, number);
            }
            (Place::Register(to), _) => {
                let b = self.readable(b, size.max(4));
                self.asm.alu(op, size, to, b);
            }
            (Place::Stack(_), Operand::At(Place::Register(b))) => self.asm.alu_to(op, size, to, b),
            (Place::Stack(_), _) => {
                self.load(Reg::RAX, b, size.max(4));
                self.asm.alu_to(op, size, to, Reg::RAX);
            }
        }
    }

    pub(super) fn arithmetic(&mut self, node: Node) {
        let (g, op) = (self.known.g, self.known.g.op(node));
        let result = g.output(node, 0);
        let Some(to) = self.place_of(result) else { return };
        let (number, size) = (g.number(result), self.known.width(result));
        let alu = match op {
            Op::Add => Alu::Add,
            Op::Sub => Alu::Sub,
            Op::And => Alu::And,
            Op::Or => Alu::Or,
            Op::Xor => Alu::Xor,
            Op::Mul => return self.product(node, to, number, size),
            _ => unreachable!("{op:?} is not arithmetic"),
        };
        let can_grow = number.size < 4 && matches!(op, Op::Add | Op::Sub);
        let (a, b) = self.ordered(node, to);
        if !can_grow && self.is_on_stack(Some(to), a) {
            return self.alu(alu, size, to, b);
        }
        let work = self.workplace(Some(to), a, b);
        self.load(work, a, size);
        self.alu(alu, size, Place::Register(work), b);
        if can_grow {
            self.normalize(work, number);
        }
        self.put(to, work, size);
    }

    fn product(&mut self, node: Node, to: Place, number: Number, size: u32) {
        let home = if let Place::Register(_) = to { to } else { Place::Register(Reg::RAX) };
        let (a, b) = self.ordered(node, home);
        let work = self.workplace(Some(to), a, b);
        match (a, b) {
            (Operand::At(a), Operand::Number(by)) if size == 4 || fits_i32(by) => {
                self.asm.multiply_number(size, work, a, by);
            }
            _ => {
                self.load(work, a, size);
                let b = self.readable(b, size);
                self.asm.multiply(size, work, b);
            }
        }
        self.normalize(work, number);
        self.put(to, work, size);
    }

    pub(super) fn negation(&mut self, node: Node) {
        let result = self.known.g.output(node, 0);
        let Some(to) = self.place_of(result) else { return };
        let (number, size) = (self.known.g.number(result), self.known.width(result));
        let a = self.read(self.known.g.inputs(node)[0]);
        let is_bool = number.kind == TypeKind::Bool;
        let work = self.workplace(Some(to), a, a);
        let stays = self.is_on_stack(Some(to), a) && (number.size >= 4 || is_bool);
        let at = if stays { to } else { Place::Register(work) };
        if !stays {
            self.load(work, a, size);
        }
        match self.known.g.op(node) {
            Op::Neg => self.asm.unary(Unary::Negate, size, at),
            _ if is_bool => self.asm.alu_number(Alu::Xor, 4, at, 1),
            _ => self.asm.unary(Unary::Not, size, at),
        }
        if !stays {
            self.normalize(work, number);
            self.put(to, work, size);
        }
    }

    pub(super) fn shift(&mut self, node: Node) {
        let result = self.known.g.output(node, 0);
        let Some(to) = self.place_of(result) else { return };
        let (number, size) = (self.known.g.number(result), self.known.width(result));
        let (a, by) = self.both(node);
        let shift = match (self.known.g.op(node), number.kind.is_signed()) {
            (Op::Shl, _) => Shift::Left,
            (_, true) => Shift::RightSigned,
            (_, false) => Shift::Right,
        };
        let work = self.workplace(Some(to), a, a);
        let can_grow = number.size < 4 && shift == Shift::Left;
        let stays = self.is_on_stack(Some(to), a) && !can_grow;
        let at = if stays { to } else { Place::Register(work) };
        let most = i64::from(number.bits() - 1);
        if !matches!(by, Operand::Number(_)) {
            // Before the other operand, which may be about to take the place of this one.
            self.load(Reg::RCX, by, 4);
            if number.size < 4 {
                self.asm.alu_number(Alu::And, 4, Place::Register(Reg::RCX), most);
            }
        }
        if !stays {
            self.load(work, a, size);
        }
        match by {
            Operand::Number(by) if by & most == 0 => {}
            Operand::Number(by) => self.asm.shift_number(shift, size, at, (by & most) as u8),
            _ => self.asm.shift(shift, size, at),
        }
        if !stays {
            if can_grow {
                self.normalize(work, number);
            }
            self.put(to, work, size);
        }
    }

    pub(super) fn division(&mut self, node: Node) {
        let result = self.known.g.output(node, 0);
        let Some(to) = self.place_of(result) else { return };
        let size = self.known.width(result);
        let (a, mut b) = self.both(node);
        if b == Operand::At(Place::Register(Reg::RAX)) {
            self.asm.load(size, Reg::RCX, Place::Register(Reg::RAX));
            b = Operand::At(Place::Register(Reg::RCX));
        }
        let b = self.readable(b, size);
        self.load(Reg::RAX, a, size);
        if self.known.g.number(result).kind.is_signed() {
            self.asm.spread_sign(size);
            self.asm.unary(Unary::DivideSigned, size, b);
        } else {
            self.asm.clear(Reg::RDX);
            self.asm.unary(Unary::Divide, size, b);
        }
        self.put(to, if self.known.g.op(node) == Op::Div { Reg::RAX } else { Reg::RDX }, size);
    }

    pub(super) fn cast(&mut self, node: Node) {
        let (input, result) = (self.known.g.inputs(node)[0], self.known.g.output(node, 0));
        let Some(to) = self.place_of(result) else { return };
        let (from, number, size) = (self.known.g.number(input), self.known.g.number(result), self.known.width(result));
        let work = self.workplace(Some(to), Operand::Nothing, Operand::Nothing);
        match self.read(input) {
            Operand::Number(_) => {
                let converted = self.known_result(node).expect("every number can be converted");
                self.load(work, Operand::Number(converted), size);
            }
            Operand::At(place) => match number.size {
                8 if from.size < 8 => self.asm.extend(8, work, place, 4, from.kind.is_signed()),
                4 | 8 => self.load(work, Operand::At(place), size),
                _ if fits(from, number) => self.load(work, Operand::At(place), size),
                small => self.asm.extend(4, work, place, small, number.kind.is_signed()),
            },
            other => unreachable!("{other:?} is not converted"),
        }
        self.put(to, work, size);
    }

    /// Computes the answer to a comparison as a value.
    pub(super) fn answer(&mut self, node: Node) {
        let when = self.compare(node);
        if let Some(to) = self.place_of(self.known.g.output(node, 0)) {
            self.put_answer(to, when);
        }
    }

    fn put_answer(&mut self, to: Place, when: Condition) {
        let work = self.workplace(Some(to), Operand::Nothing, Operand::Nothing);
        self.asm.set_if(when, work);
        self.asm.extend(4, work, Place::Register(work), 1, false);
        self.put(to, work, 4);
    }

    /// The answer to a comparison, if both sides of it are numbers known now.
    pub(super) fn known_answer(&self, node: Node) -> Option<i64> {
        if self.known.g.op(node).is_comparison() { self.known_result(node) } else { None }
    }

    /// What an operation gives, if it takes nothing but numbers known now.
    fn known_result(&self, node: Node) -> Option<i64> {
        let g = self.known.g;
        let (inputs, result) = (g.inputs(node), g.number(g.output(node, 0)));
        let mut bits = [0; 2];
        for (bits, input) in bits.iter_mut().zip(inputs) {
            let Operand::Number(number) = self.read(*input) else { return None };
            *bits = g.number(*input).write(number.into());
        }
        let [first, _] = compute(g.op(node), g.number(inputs[0]), result, &bits[..inputs.len()])?;
        Some(result.read(first) as i64)
    }

    /// Makes sure that the flags hold the answer of a node, and says which of them mean yes.
    pub(super) fn answer_in_flags(&mut self, node: Node) -> Condition {
        if self.known.g.op(node).is_comparison() {
            return self.compare(node);
        }
        self.last_flags.take().expect("the branch comes right behind the node that sets the flags")
    }

    fn compare(&mut self, node: Node) -> Condition {
        let input = self.known.g.inputs(node)[0];
        let size = self.known.width(input);
        let mut when = condition(self.known.g.op(node), self.known.g.number(input).kind.is_signed());
        let (mut a, mut b) = self.both(node);
        if let Operand::Number(_) = a {
            (a, b) = (b, a);
            when = when.mirrored();
        }
        match (a, b) {
            (Operand::At(Place::Register(a)), Operand::Number(0)) => self.asm.test(size, a),
            (Operand::At(a), b) => self.alu(Alu::Compare, size, a, b),
            (a, b) => {
                self.load(Reg::RAX, a, size);
                self.alu(Alu::Compare, size, Place::Register(Reg::RAX), b);
            }
        }
        when
    }

    /// Arithmetic that also says whether the result fits.
    pub(super) fn checked(&mut self, node: Node) {
        let (g, op) = (self.known.g, self.known.g.op(node));
        let (result, flag) = (g.output(node, 0), g.output(node, 1));
        let to = self.place_of(result);
        let (number, is_signed) = (g.number(result), g.number(result).kind.is_signed());
        let size = self.known.width(result);
        let home = match (op, to) {
            (Op::MulOverflow, Some(Place::Register(_))) if is_signed && number.size >= 4 => to,
            (Op::MulOverflow, _) => None,
            _ => to,
        };
        let (a, b) = self.ordered(node, home.unwrap_or(Place::Register(Reg::RAX)));
        let mut when = if is_signed { Condition::OVERFLOW } else { Condition::BELOW };
        let mut work = self.workplace(to, a, b);
        let mut stays = false;
        match op {
            Op::MulOverflow if number.size < 4 => {
                // The exact result fits 32 bits. It fits the smaller number if extending that changes nothing.
                self.load(Reg::RAX, a, 4);
                let b = self.readable(b, 4);
                self.asm.multiply(4, Reg::RAX, b);
                self.asm.extend(4, Reg::RCX, Place::Register(Reg::RAX), number.size, is_signed);
                self.asm.alu(Alu::Compare, 4, Reg::RCX, Place::Register(Reg::RAX));
                (work, when) = (Reg::RCX, Condition::NOT_EQUAL);
            }
            Op::MulOverflow if is_signed => {
                self.load(work, a, size);
                let b = self.readable(b, size);
                self.asm.multiply(size, work, b);
            }
            Op::MulOverflow => {
                self.load(Reg::RAX, a, size);
                let b = self.readable(b, size);
                self.asm.unary(Unary::Multiply, size, b);
                work = Reg::RAX;
            }
            _ => {
                let alu = if op == Op::AddOverflow { Alu::Add } else { Alu::Sub };
                stays = number.size >= 4 && self.is_on_stack(to, a);
                match to {
                    Some(to) if stays => self.alu(alu, size, to, b),
                    _ => {
                        self.load(work, a, size);
                        self.alu(alu, number.size, Place::Register(work), b);
                        self.normalize(work, number);
                    }
                }
            }
        }
        // None of the moves from here on changes the flags.
        if let Some(to) = to.filter(|_| !stays) {
            self.put(to, work, size);
        }
        if self.known.values.role(node) == Role::Flags {
            self.last_flags = Some(when);
        } else if let Some(to) = self.place_of(flag) {
            self.put_answer(to, when);
        }
    }
}

/// Whether a number type has all the numbers of another one. Both have at most 32 bits.
fn fits(from: Number, to: Number) -> bool {
    match (from.kind.is_signed(), to.kind.is_signed()) {
        (true, false) => false,
        (false, true) => from.size < to.size,
        _ => from.size <= to.size,
    }
}

fn condition(op: Op, is_signed: bool) -> Condition {
    match (op, is_signed) {
        (Op::Eq, _) => Condition::EQUAL,
        (Op::Ne, _) => Condition::NOT_EQUAL,
        (Op::Lt, true) => Condition::LESS,
        (Op::Le, true) => Condition::NOT_GREATER,
        (Op::Gt, true) => Condition::GREATER,
        (Op::Ge, true) => Condition::NOT_LESS,
        (Op::Lt, false) => Condition::BELOW,
        (Op::Le, false) => Condition::NOT_ABOVE,
        (Op::Gt, false) => Condition::ABOVE,
        (Op::Ge, false) => Condition::NOT_BELOW,
        _ => unreachable!("{op:?} is not a comparison"),
    }
}
