//! What each operation computes.

use ori_graph::{Number, Op, TypeKind};

/// The outputs of an operation on numbers, or `None` if it is not defined for them. `result` is the type of the first
/// output. Operations with a single output leave the second at 0.
///
/// @contract operation.compute implements
pub fn compute(op: Op, of: Number, result: Number, inputs: &[u64]) -> Option<[u64; 2]> {
    let input = |at: usize| of.read(inputs[at]);
    let one = |number: i128| Some([result.write(number), 0]);
    let checked = |exact: i128| {
        let bits = result.write(exact);
        Some([bits, u64::from(result.read(bits) != exact)])
    };
    let divisor = || Some(input(1)).filter(|by| *by != 0 && !(*by == -1 && input(0) == of.smallest()));
    let shift = || (inputs[1] as u32) % of.bits();
    match op {
        Op::Add => one(input(0) + input(1)),
        Op::Sub => one(input(0) - input(1)),
        Op::Mul => one(input(0).wrapping_mul(input(1))),
        Op::Div => one(input(0) / divisor()?),
        Op::Rem => one(input(0) % divisor()?),
        Op::And => one(input(0) & input(1)),
        Op::Or => one(input(0) | input(1)),
        Op::Xor => one(input(0) ^ input(1)),
        Op::Shl => one(input(0) << shift()),
        Op::Shr => one(input(0) >> shift()),
        Op::Neg => one(-input(0)),
        Op::Not if of.kind == TypeKind::Bool => one(1 - input(0)),
        Op::Not => one(!input(0)),
        Op::AddOverflow => checked(input(0) + input(1)),
        Op::SubOverflow => checked(input(0) - input(1)),
        Op::MulOverflow => match input(0).checked_mul(input(1)) {
            Some(exact) => checked(exact),
            None => Some([result.write(input(0).wrapping_mul(input(1))), 1]),
        },
        Op::Eq => one((input(0) == input(1)).into()),
        Op::Ne => one((input(0) != input(1)).into()),
        Op::Lt => one((input(0) < input(1)).into()),
        Op::Le => one((input(0) <= input(1)).into()),
        Op::Gt => one((input(0) > input(1)).into()),
        Op::Ge => one((input(0) >= input(1)).into()),
        Op::Cast => one(input(0)),
        Op::Gamma | Op::Theta | Op::Const | Op::Undef | Op::Tuple | Op::Call | Op::Abort => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const I8: Number = Number { kind: TypeKind::Int, size: 1 };
    const I32: Number = Number { kind: TypeKind::Int, size: 4 };
    const U8: Number = Number { kind: TypeKind::Uint, size: 1 };
    const U64: Number = Number { kind: TypeKind::Uint, size: 8 };
    const I64: Number = Number { kind: TypeKind::Int, size: 8 };
    const BOOL: Number = Number { kind: TypeKind::Bool, size: 1 };

    /// Every pair of 8-bit numbers, compared with what Rust itself computes.
    #[test]
    fn small_numbers_behave_as_in_rust() {
        for a in 0..=u8::MAX {
            for b in 0..=u8::MAX {
                let (x, y) = (a as i8, b as i8);
                let signed = |op| compute(op, I8, I8, &[a.into(), b.into()]);
                let unsigned = |op| compute(op, U8, U8, &[a.into(), b.into()]);
                let one = |bits: u8| Some([bits.into(), 0]);
                let two = |(bits, over): (u8, bool)| Some([bits.into(), over.into()]);
                let two_signed = |(bits, over): (i8, bool)| two((bits as u8, over));

                assert_eq!(signed(Op::Add), one(x.wrapping_add(y) as u8));
                assert_eq!(signed(Op::AddOverflow), two_signed(x.overflowing_add(y)));
                assert_eq!(signed(Op::SubOverflow), two_signed(x.overflowing_sub(y)));
                assert_eq!(signed(Op::MulOverflow), two_signed(x.overflowing_mul(y)));
                assert_eq!(signed(Op::Div), x.checked_div(y).map(|n| [n as u8 as u64, 0]));
                assert_eq!(signed(Op::Rem), x.checked_rem(y).map(|n| [n as u8 as u64, 0]));
                assert_eq!(unsigned(Op::Sub), one(a.wrapping_sub(b)));
                assert_eq!(unsigned(Op::AddOverflow), two(a.overflowing_add(b)));
                assert_eq!(unsigned(Op::SubOverflow), two(a.overflowing_sub(b)));
                assert_eq!(unsigned(Op::MulOverflow), two(a.overflowing_mul(b)));
                assert_eq!(unsigned(Op::Div), a.checked_div(b).map(|n| [n.into(), 0]));
                assert_eq!(unsigned(Op::Rem), a.checked_rem(b).map(|n| [n.into(), 0]));
                assert_eq!(unsigned(Op::Xor), one(a ^ b));
                assert_eq!(signed(Op::Shr), one(x.wrapping_shr(b.into()) as u8));
                assert_eq!(unsigned(Op::Shr), one(a.wrapping_shr(b.into())));
                assert_eq!(unsigned(Op::Shl), one(a.wrapping_shl(b.into())));
                assert_eq!(compute(Op::Lt, I8, BOOL, &[a.into(), b.into()]), one((x < y).into()));
                assert_eq!(compute(Op::Lt, U8, BOOL, &[a.into(), b.into()]), one((a < b).into()));
            }
        }
    }

    #[test]
    fn the_largest_numbers_do_not_overflow_the_arithmetic_itself() {
        let (min, max) = (i64::MIN as u64, u64::MAX);
        assert_eq!(compute(Op::MulOverflow, U64, U64, &[max, max]), Some([1, 1]));
        assert_eq!(compute(Op::MulOverflow, I64, I64, &[min, min]), Some([0, 1]));
        assert_eq!(compute(Op::Div, I64, I64, &[min, max]), None);
        assert_eq!(compute(Op::Neg, I64, I64, &[min]), Some([min, 0]));
        assert_eq!(compute(Op::Shl, U64, U64, &[max, 63]), Some([1 << 63, 0]));
        assert_eq!(compute(Op::Not, U64, U64, &[0]), Some([max, 0]));
    }

    #[test]
    fn casts_extend_by_the_sign_of_what_they_come_from() {
        assert_eq!(compute(Op::Cast, I8, I32, &[0xff]), Some([0xffff_ffff, 0]));
        assert_eq!(compute(Op::Cast, U8, I32, &[0xff]), Some([0xff, 0]));
        assert_eq!(compute(Op::Cast, I32, U64, &[0xffff_fffe]), Some([u64::MAX - 1, 0]));
        assert_eq!(compute(Op::Cast, U64, I8, &[0x1234]), Some([0x34, 0]));
        assert_eq!(compute(Op::Not, BOOL, BOOL, &[1]), Some([0, 0]));
    }
}
