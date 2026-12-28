//! The types of values.

use crate::columns::column_enum;

column_enum! {
/// What sort of type it is. The table of a graph adds size, parts and name.
///
/// @contract number.kind implements
TypeKind {
    /// The order of effects. It takes no space.
    State,
    /// `!`, the type without values.
    Never,
    /// Its parts are the types of its fields. `()` has none.
    Tuple,
    Bool,
    Char,
    /// A signed whole number of the type's size.
    Int,
    /// An unsigned whole number of the type's size.
    Uint,
    /// Which way the code goes: the number of a region to choose, or of the place that it jumps to when it leaves a
    /// branch or a loop early. The compiler makes these. They are not values of the program.
    Way,
    /// One particular function. It takes no space, since the type says which one it is. Its parts are the types of its
    /// parameters followed by that of its result, and its name is the symbol to call.
    Function,
    /// Something this compiler can pass on but not look into. The name is the type as written in Rust.
    Opaque,
}
}

/// Some kinds of types.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Kinds(u32);

impl Kinds {
    pub const ANY: Kinds = Kinds::of(TypeKind::ALL);
    pub const INTEGERS: Kinds = Kinds::of(&[TypeKind::Int, TypeKind::Uint]);
    /// Numbers, and whatever is held as one.
    pub const SCALARS: Kinds =
        Kinds::of(&[TypeKind::Bool, TypeKind::Char, TypeKind::Int, TypeKind::Uint, TypeKind::Way]);

    pub const fn of(kinds: &[TypeKind]) -> Kinds {
        let (mut bits, mut at) = (0, 0);
        while at < kinds.len() {
            bits |= 1 << kinds[at] as u32;
            at += 1;
        }
        Kinds(bits)
    }

    #[inline]
    pub fn contains(self, kind: TypeKind) -> bool {
        self.0 >> kind as u32 & 1 != 0
    }
}

impl TypeKind {
    /// Whether it is a number, or something held as one.
    #[inline]
    pub fn is_scalar(self) -> bool {
        Kinds::SCALARS.contains(self)
    }

    /// @contract number.is_signed implements
    #[inline]
    pub fn is_signed(self) -> bool {
        self == TypeKind::Int
    }
}

/// The type of a number, as far as its bits go.
///
/// @contract number.type implements
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Number {
    pub kind: TypeKind,
    /// In bytes, at most 8.
    pub size: u32,
}

impl Number {
    /// @contract number.bits implements
    #[inline]
    pub fn bits(self) -> u32 {
        self.size * 8
    }

    /// The number that these bits stand for.
    ///
    /// @contract number.read implements
    #[inline]
    pub fn read(self, bits: u64) -> i128 {
        let unused = 128 - self.bits();
        if self.kind.is_signed() {
            (i128::from(bits) << unused) >> unused
        } else {
            ((u128::from(bits) << unused) >> unused) as i128
        }
    }

    /// The lowest bits of a number, as many as fit.
    ///
    /// @contract number.write implements
    #[inline]
    pub fn write(self, number: i128) -> u64 {
        (number as u64) & (u64::MAX >> (64 - self.bits()))
    }

    /// The smallest number of the type.
    ///
    /// @contract number.smallest implements
    #[inline]
    pub fn smallest(self) -> i128 {
        if self.kind.is_signed() { -(1 << (self.bits() - 1)) } else { 0 }
    }
}
