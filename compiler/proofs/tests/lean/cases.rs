//! Numbers to compute with: those where something can go wrong, and others.

use fastrand::Rng;
use ori_graph::{Number, TypeKind};

/// Every type that a number can have, also those that the compiler has no use for.
pub fn types() -> impl Iterator<Item = Number> {
    TypeKind::ALL.iter().flat_map(|kind| (1..=8).map(|size| Number { kind: *kind, size }))
}

/// The bits of the numbers where most goes wrong: 0, 1, -1 or the largest one, and those at the bound of numbers with a sign.
pub fn corners(of: Number) -> [u64; 5] {
    let half = 1_i128 << (of.bits() - 1);
    [0, 1, -1, half, half - 1].map(|number| of.write(number))
}

/// Numbers around the bounds of a type, and around those of all that is computed in.
pub fn numbers_near(random: &mut Rng, of: Number) -> Vec<i128> {
    let half = 1_i128 << (of.bits() - 1);
    let bounds = [0, half, -half, 2 * half, -2 * half, i128::MAX, i128::MIN];
    let near = bounds.iter().flat_map(|bound| [-1, 0, 1].map(|away| bound.wrapping_add(away)));
    near.chain((0..4).map(|_| random.i128(..))).collect()
}

/// Bits that hold such a number, now and then with others set that the type does not have.
pub fn bits_like(random: &mut Rng, of: Number) -> u64 {
    let near = numbers_near(random, of);
    let number = near[random.usize(..near.len())];
    let bits = if of.kind == TypeKind::Bool && random.u8(..8) > 0 { number & 1 } else { number };
    if random.u8(..8) > 0 { of.write(bits) } else { bits as u64 }
}
