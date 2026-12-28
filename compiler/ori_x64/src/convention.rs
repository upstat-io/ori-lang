//! Which registers and stack places functions use to call each other: the System V convention, for numbers and pointers.

use ori_graph::TypeKind;

use crate::asm::{Reg, RegisterSet};

/// The registers of the first arguments. Any more lie on the stack.
pub const ARGUMENTS: [Reg; 6] = [Reg::RDI, Reg::RSI, Reg::RDX, Reg::RCX, Reg::R8, Reg::R9];

pub const RESULT: Reg = Reg::RAX;

/// The registers that values can be kept in. `rax`, `rcx` and `rdx` are never among them: some instructions work on them
/// alone, and all others use them for what lasts no longer than a node.
#[derive(Clone, Copy, Debug)]
pub struct Registers {
    /// A call may change these.
    pub lost: RegisterSet,
    /// A function that uses these restores them before it returns.
    pub kept: RegisterSet,
}

impl Default for Registers {
    fn default() -> Self {
        Registers {
            lost: [Reg::RSI, Reg::RDI, Reg::R8, Reg::R9, Reg::R10, Reg::R11].into(),
            kept: [Reg::RBX, Reg::RBP, Reg::R12, Reg::R13, Reg::R14, Reg::R15].into(),
        }
    }
}

/// Whether an argument or result of this kind is handed over at all. Types without a size are not.
pub fn takes_place(kind: TypeKind) -> bool {
    kind.is_scalar() || kind == TypeKind::Opaque
}
