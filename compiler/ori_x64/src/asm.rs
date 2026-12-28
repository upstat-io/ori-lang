//! Writes x86-64 instructions.

use ori_graph::Text;

use crate::layout::{Block, Label, Leave};

/// A general register, by the number that instructions use for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Reg(pub u8);

impl Reg {
    pub const RAX: Reg = Reg(0);
    pub const RCX: Reg = Reg(1);
    pub const RDX: Reg = Reg(2);
    pub const RBX: Reg = Reg(3);
    pub const RSP: Reg = Reg(4);
    pub const RBP: Reg = Reg(5);
    pub const RSI: Reg = Reg(6);
    pub const RDI: Reg = Reg(7);
    pub const R8: Reg = Reg(8);
    pub const R9: Reg = Reg(9);
    pub const R10: Reg = Reg(10);
    pub const R11: Reg = Reg(11);
    pub const R12: Reg = Reg(12);
    pub const R13: Reg = Reg(13);
    pub const R14: Reg = Reg(14);
    pub const R15: Reg = Reg(15);

    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// Some of the general registers, one bit for each.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct RegisterSet(u16);

impl RegisterSet {
    pub fn contains(self, register: Reg) -> bool {
        self.0 >> register.0 & 1 == 1
    }

    pub fn insert(&mut self, register: Reg) {
        self.0 |= 1 << register.0;
    }

    pub fn with(self, others: RegisterSet) -> RegisterSet {
        RegisterSet(self.0 | others.0)
    }

    /// Those that are in both.
    pub fn and(self, others: RegisterSet) -> RegisterSet {
        RegisterSet(self.0 & others.0)
    }

    pub fn without(self, others: RegisterSet) -> RegisterSet {
        RegisterSet(self.0 & !others.0)
    }

    pub fn count(self) -> usize {
        self.0.count_ones() as usize
    }

    /// The register with the lowest number.
    pub fn first(self) -> Option<Reg> {
        (self.0 != 0).then_some(Reg(self.0.trailing_zeros() as u8))
    }

    /// The registers in the order of their numbers.
    pub fn iter(self) -> Members {
        Members(self)
    }
}

/// What is left of a set while it is gone through.
pub struct Members(RegisterSet);

impl Iterator for Members {
    type Item = Reg;

    fn next(&mut self) -> Option<Reg> {
        let first = self.0.first()?;
        self.0 = self.0.without(RegisterSet(1 << first.0));
        Some(first)
    }
}

impl DoubleEndedIterator for Members {
    fn next_back(&mut self) -> Option<Reg> {
        let last = 15u32.checked_sub(self.0.0.leading_zeros())?;
        self.0 = self.0.without(RegisterSet(1 << last));
        Some(Reg(last as u8))
    }
}

impl FromIterator<Reg> for RegisterSet {
    fn from_iter<I: IntoIterator<Item = Reg>>(registers: I) -> Self {
        let mut set = RegisterSet::default();
        registers.into_iter().for_each(|register| set.insert(register));
        set
    }
}

impl<const COUNT: usize> From<[Reg; COUNT]> for RegisterSet {
    fn from(registers: [Reg; COUNT]) -> Self {
        registers.into_iter().collect()
    }
}

/// Where a value is held.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Register(Reg),
    /// So many bytes above the stack pointer.
    Stack(u32),
}

/// What a conditional jump asks of the flags, by the number that instructions use for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Condition(pub u8);

impl Condition {
    pub const OVERFLOW: Condition = Condition(0);
    /// Unsigned less, and also: the result did not fit an unsigned number.
    pub const BELOW: Condition = Condition(2);
    pub const NOT_BELOW: Condition = Condition(3);
    pub const EQUAL: Condition = Condition(4);
    pub const NOT_EQUAL: Condition = Condition(5);
    pub const NOT_ABOVE: Condition = Condition(6);
    pub const ABOVE: Condition = Condition(7);
    pub const LESS: Condition = Condition(12);
    pub const NOT_LESS: Condition = Condition(13);
    pub const NOT_GREATER: Condition = Condition(14);
    pub const GREATER: Condition = Condition(15);

    pub fn opposite(self) -> Condition {
        Condition(self.0 ^ 1)
    }

    /// The same question after the two sides of the comparison have changed places.
    pub fn mirrored(self) -> Condition {
        match self {
            Condition::BELOW => Condition::ABOVE,
            Condition::ABOVE => Condition::BELOW,
            Condition::NOT_BELOW => Condition::NOT_ABOVE,
            Condition::NOT_ABOVE => Condition::NOT_BELOW,
            Condition::LESS => Condition::GREATER,
            Condition::GREATER => Condition::LESS,
            Condition::NOT_LESS => Condition::NOT_GREATER,
            Condition::NOT_GREATER => Condition::NOT_LESS,
            other => other,
        }
    }
}

/// The operations that share one scheme of encoding, by the number that stands for them in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Alu {
    Add = 0,
    Or = 1,
    And = 4,
    Sub = 5,
    Xor = 6,
    Compare = 7,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shift {
    Left = 4,
    Right = 5,
    RightSigned = 7,
}

/// Operations on one operand. The last three also use `rax` and `rdx`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unary {
    Not = 2,
    Negate = 3,
    Multiply = 4,
    Divide = 6,
    DivideSigned = 7,
}

/// The operands of an instruction: one is always a register, or a number that belongs to the opcode.
struct Operands {
    register: u8,
    place: Place,
    /// Whether the two are bytes. Four of the byte registers can only be named with a prefix.
    bytes: (bool, bool),
}

/// Instructions one after another. Sizes are in bytes, and are 4 or 8 where nothing else is said.
#[derive(Default)]
pub struct Assembler {
    pub bytes: Vec<u8>,
    /// Everything that has been written except for what follows the last jump or label.
    pub blocks: Vec<Block>,
    /// By label: the number of the block that begins there.
    pub labels: Vec<u32>,
    /// Where the address of a function that is called has to be filled in, among the bytes.
    pub calls: Vec<(u32, Text)>,
    /// Where the block begins that is being written, and whether a label leads there.
    start: u32,
    has_label: bool,
}

pub fn fits_i8(number: i64) -> bool {
    i8::try_from(number).is_ok()
}

pub fn fits_i32(number: i64) -> bool {
    i32::try_from(number).is_ok()
}

impl Assembler {
    /// Forgets everything that has been written, but keeps the memory.
    pub fn restart(&mut self) {
        self.bytes.clear();
        self.blocks.clear();
        self.labels.clear();
        self.calls.clear();
        (self.start, self.has_label) = (0, false);
    }

    /// Ends the last block, if it has not come to its end yet.
    pub fn finish(&mut self) {
        if self.is_begun() || self.has_label {
            self.end(Leave::Never);
        }
    }

    pub fn label(&mut self) -> Label {
        self.labels.push(u32::MAX);
        Label(self.labels.len() as u32 - 1)
    }

    /// Whether anything stands behind the last jump or label.
    fn is_begun(&self) -> bool {
        self.bytes.len() as u32 > self.start
    }

    fn end(&mut self, leave: Leave) {
        let end = self.bytes.len() as u32;
        self.blocks.push(Block { start: self.start, end, leave });
        (self.start, self.has_label) = (end, false);
    }

    /// The code from here on is where jumps to the label lead.
    pub fn bind(&mut self, label: Label) {
        if self.is_begun() {
            self.end(Leave::Next);
        }
        self.labels[label.index()] = self.blocks.len() as u32;
        self.has_label = true;
    }

    pub fn jump(&mut self, to: Label) {
        if !self.is_begun()
            && !self.has_label
            && let Some(Block { leave: Leave::When(_, _, or @ None), .. }) = self.blocks.last_mut()
        {
            *or = Some(to);
            return;
        }
        self.end(Leave::To(to));
    }

    pub fn jump_if(&mut self, when: Condition, to: Label) {
        self.end(Leave::When(when, to, None));
    }

    pub fn call(&mut self, symbol: Text) {
        self.bytes.push(0xE8);
        self.calls.push((self.bytes.len() as u32, symbol));
        self.bytes.extend_from_slice(&[0; 4]);
    }

    pub fn ret(&mut self) {
        self.bytes.push(0xC3);
        self.end(Leave::Never);
    }

    /// Ends the program with an illegal instruction.
    pub fn trap(&mut self) {
        self.bytes.extend_from_slice(&[0x0F, 0x0B]);
        self.end(Leave::Never);
    }

    fn write(&mut self, size: u32, opcode: &[u8], operands: Operands, number: &[u8]) {
        let Operands { register, place, bytes } = operands;
        let base = match place {
            Place::Register(r) => r.0,
            Place::Stack(_) => Reg::RSP.0,
        };
        if size == 2 {
            self.bytes.push(0x66);
        }
        let prefix = 0x40 | u8::from(size == 8) << 3 | (register >> 3) << 2 | base >> 3;
        let hidden = 4..8;
        let is_hidden = (bytes.0 && hidden.contains(&register))
            || (bytes.1 && matches!(place, Place::Register(r) if hidden.contains(&r.0)));
        if prefix != 0x40 || is_hidden {
            self.bytes.push(prefix);
        }
        self.bytes.extend_from_slice(opcode);
        let fields = (register & 7) << 3 | base & 7;
        match place {
            Place::Register(_) => self.bytes.push(0xC0 | fields),
            // The second byte says that the address is the stack pointer alone.
            Place::Stack(0) => self.bytes.extend_from_slice(&[fields, 0x24]),
            Place::Stack(above @ 1..=127) => self.bytes.extend_from_slice(&[0x40 | fields, 0x24, above as u8]),
            Place::Stack(above) => {
                self.bytes.extend_from_slice(&[0x80 | fields, 0x24]);
                self.bytes.extend_from_slice(&above.to_le_bytes());
            }
        }
        self.bytes.extend_from_slice(number);
    }

    /// An instruction whose register is part of the opcode's last byte.
    fn write_short(&mut self, wide: bool, opcode: u8, register: Reg, number: &[u8]) {
        let prefix = 0x40 | u8::from(wide) << 3 | register.0 >> 3;
        if prefix != 0x40 {
            self.bytes.push(prefix);
        }
        self.bytes.push(opcode | register.0 & 7);
        self.bytes.extend_from_slice(number);
    }

    fn plain(&mut self, size: u32, opcode: &[u8], register: u8, place: Place) {
        self.write(size, opcode, Operands { register, place, bytes: (false, false) }, &[]);
    }

    pub fn push(&mut self, register: Reg) {
        self.write_short(false, 0x50, register, &[]);
    }

    pub fn pop(&mut self, register: Reg) {
        self.write_short(false, 0x58, register, &[]);
    }

    pub fn load(&mut self, size: u32, to: Reg, from: Place) {
        self.plain(size, &[0x8B], to.0, from);
    }

    pub fn store(&mut self, size: u32, to: Place, from: Reg) {
        self.plain(size, &[0x89], from.0, to);
    }

    /// Puts a number into a register and leaves the flags as they are.
    pub fn set_register(&mut self, size: u32, to: Reg, number: i64) {
        if size == 4 || u32::try_from(number).is_ok() {
            // The upper half becomes zero.
            self.write_short(false, 0xB8, to, &(number as u32).to_le_bytes());
        } else if fits_i32(number) {
            let operands = Operands { register: 0, place: Place::Register(to), bytes: (false, false) };
            self.write(8, &[0xC7], operands, &(number as i32).to_le_bytes());
        } else {
            self.write_short(true, 0xB8, to, &number.to_le_bytes());
        }
    }

    /// Puts a number, which must fit 32 bits, into memory.
    pub fn set_stack(&mut self, size: u32, above: u32, number: i64) {
        assert!(size == 4 || fits_i32(number), "{number} does not fit into the instruction");
        let operands = Operands { register: 0, place: Place::Stack(above), bytes: (false, false) };
        self.write(size, &[0xC7], operands, &(number as i32).to_le_bytes());
    }

    /// Puts zero into a register. It changes the flags.
    pub fn clear(&mut self, register: Reg) {
        self.plain(4, &[0x33], register.0, Place::Register(register));
    }

    /// `to = to op from`, for operands of 1, 2, 4 or 8 bytes.
    pub fn alu(&mut self, op: Alu, size: u32, to: Reg, from: Place) {
        let is_byte = size == 1;
        let opcode = (op as u8) << 3 | if is_byte { 2 } else { 3 };
        self.write(size, &[opcode], Operands { register: to.0, place: from, bytes: (is_byte, is_byte) }, &[]);
    }

    /// `to = to op from`, where it is the first operand that can lie on the stack.
    pub fn alu_to(&mut self, op: Alu, size: u32, to: Place, from: Reg) {
        let is_byte = size == 1;
        let opcode = (op as u8) << 3 | if is_byte { 0 } else { 1 };
        self.write(size, &[opcode], Operands { register: from.0, place: to, bytes: (is_byte, is_byte) }, &[]);
    }

    /// `to = to op number`, for operands of 1, 2, 4 or 8 bytes. The number must fit 32 bits.
    pub fn alu_number(&mut self, op: Alu, size: u32, to: Place, number: i64) {
        // Only the lowest bits count, so the number that is nearest to zero stands for all that share them.
        let number = match size {
            1 => i64::from(number as i8),
            2 => i64::from(number as i16),
            4 => i64::from(number as i32),
            _ => number,
        };
        assert!(fits_i32(number), "{number} does not fit into the instruction");
        let operands = Operands { register: op as u8, place: to, bytes: (false, size == 1) };
        let bytes = number.to_le_bytes();
        match size {
            1 => self.write(size, &[0x80], operands, &bytes[..1]),
            _ if fits_i8(number) => self.write(size, &[0x83], operands, &bytes[..1]),
            2 => self.write(size, &[0x81], operands, &bytes[..2]),
            _ => self.write(size, &[0x81], operands, &bytes[..4]),
        }
    }

    /// Sets the flags as a comparison with zero does.
    pub fn test(&mut self, size: u32, register: Reg) {
        self.plain(size, &[0x85], register.0, Place::Register(register));
    }

    /// `to = to * from`, for operands of 2, 4 or 8 bytes. The overflow flag says whether a signed result did not fit.
    pub fn multiply(&mut self, size: u32, to: Reg, from: Place) {
        self.plain(size, &[0x0F, 0xAF], to.0, from);
    }

    /// `to = from * number`. The number must fit 32 bits.
    pub fn multiply_number(&mut self, size: u32, to: Reg, from: Place, number: i64) {
        let number = if size == 4 { i64::from(number as i32) } else { number };
        assert!(fits_i32(number), "{number} does not fit into the instruction");
        let operands = Operands { register: to.0, place: from, bytes: (false, false) };
        let bytes = number.to_le_bytes();
        if fits_i8(number) {
            self.write(size, &[0x6B], operands, &bytes[..1]);
        } else {
            self.write(size, &[0x69], operands, &bytes[..4]);
        }
    }

    pub fn unary(&mut self, op: Unary, size: u32, of: Place) {
        self.plain(size, &[0xF7], op as u8, of);
    }

    /// Fills `rdx` for a division with the sign of `rax`.
    pub fn spread_sign(&mut self, size: u32) {
        self.bytes.extend_from_slice(if size == 8 { &[0x48, 0x99] } else { &[0x99] });
    }

    /// Shifts by as many bits as `rcx` says.
    pub fn shift(&mut self, op: Shift, size: u32, of: Place) {
        self.plain(size, &[0xD3], op as u8, of);
    }

    pub fn shift_number(&mut self, op: Shift, size: u32, of: Place, by: u8) {
        let operands = Operands { register: op as u8, place: of, bytes: (false, false) };
        self.write(size, &[0xC1], operands, &[by]);
    }

    /// Fills a register from a number of 1, 2 or 4 bytes. A signed one is spread over `size` bytes, any other over all 8.
    pub fn extend(&mut self, size: u32, to: Reg, from: Place, from_size: u32, signed: bool) {
        let operands = Operands { register: to.0, place: from, bytes: (false, from_size == 1) };
        match (from_size, signed) {
            (1, false) => self.write(4, &[0x0F, 0xB6], operands, &[]),
            (2, false) => self.write(4, &[0x0F, 0xB7], operands, &[]),
            (4, false) => self.load(4, to, from),
            (1, true) => self.write(size, &[0x0F, 0xBE], operands, &[]),
            (2, true) => self.write(size, &[0x0F, 0xBF], operands, &[]),
            (4, true) if size == 8 => self.write(8, &[0x63], operands, &[]),
            (4, true) => self.load(4, to, from),
            _ => unreachable!("a number of {from_size} bytes is not extended"),
        }
    }

    /// Makes the lowest byte of a register 1 if the condition holds and 0 if not.
    pub fn set_if(&mut self, when: Condition, register: Reg) {
        let operands = Operands { register: 0, place: Place::Register(register), bytes: (false, true) };
        self.write(4, &[0x0F, 0x90 | when.0], operands, &[]);
    }
}
