//! Every operation on every type, with every kind of operand, compared with what the operation is defined to give.

use std::collections::HashMap;

use ori_eval::compute;
use ori_graph::{Builder, Graph, Number, Op, Type, TypeKind, Value, check};
use ori_samples::Random;

use crate::driver::{End, register_sets, run};

pub const fn int(size: u32) -> Number {
    Number { kind: TypeKind::Int, size }
}

pub const fn uint(size: u32) -> Number {
    Number { kind: TypeKind::Uint, size }
}

pub const BOOL: Number = Number { kind: TypeKind::Bool, size: 1 };
const CHAR: Number = Number { kind: TypeKind::Char, size: 4 };
pub const WHOLE: [Number; 8] = [int(1), int(2), int(4), int(8), uint(1), uint(2), uint(4), uint(8)];

/// How the two operands come in. A number is one of the interesting ones for its type.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Form {
    Parameters,
    Same,
    NumberSecond(u64),
    NumberFirst(u64),
}

/// What happens to the output of the operation that is looked at.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Use {
    /// It is returned.
    Return(usize),
    /// It decides which of two other numbers is returned.
    Decide(usize),
    /// It decides whether the first output is returned as it is or with all bits turned around.
    DecideOnFirst,
}

struct Case {
    op: Op,
    of: Number,
    second: Number,
    result: Number,
    form: Form,
    usage: Use,
}

/// Numbers at which something changes, and a few others.
fn interesting(number: Number, random: &mut Random) -> Vec<u64> {
    if number == BOOL {
        return vec![0, 1];
    }
    if number == CHAR {
        return vec![0, 65, 0xD7FF, 0xE000, 0x10_FFFF];
    }
    let (min, max) = (number.smallest(), number.smallest() + (1 << number.bits()) - 1);
    let near = [min, min + 1, -1, 0, 1, 2, 10, number.bits().into(), max - 1, max, max / 3, 1 << (number.bits() / 2)];
    let mut all: Vec<u64> = near.into_iter().map(|n| number.write(n)).collect();
    all.extend((0..2).map(|_| number.write(random.below(u64::MAX).into())));
    all.sort_unstable();
    all.dedup();
    all
}

/// A table of the types that a graph uses.
pub fn type_of(b: &mut Builder, number: Number) -> Type {
    b.ty(number.kind, number.size, "", &[])
}

fn graph(case: &Case) -> Graph {
    let Case { op, of, second, result, form, usage } = *case;
    let mut b = Builder::new();
    let (of, second_type) = (type_of(&mut b, of), type_of(&mut b, second));
    let result = type_of(&mut b, result);
    let parameters = [b.parameter(of), b.parameter(second_type)];
    let state = b.state_type();
    let state = b.parameter(state);
    let inputs: Vec<Value> = match form {
        Form::Parameters => parameters.to_vec(),
        Form::Same => vec![parameters[0]; 2],
        Form::NumberSecond(bits) => vec![parameters[0], b.constant(second_type, bits)],
        Form::NumberFirst(bits) => vec![b.constant(of, bits), parameters[1]],
    };
    let count = if matches!(op, Op::Neg | Op::Not | Op::Cast) { 1 } else { 2 };
    let boolean = b.bool_type();
    let is_checked = matches!(op, Op::AddOverflow | Op::SubOverflow | Op::MulOverflow);
    let types = if is_checked { vec![result, boolean] } else { vec![result] };
    let node = b.node(op, 0, &inputs[..count], &types);
    let returned = match usage {
        Use::Return(at) => b.output(node, at),
        Use::Decide(at) => {
            let output = b.output(node, at);
            let byte = type_of(&mut b, uint(1));
            let choice = b.begin_choice(output, 2);
            for (way, number) in [(0, 100), (1, 200)] {
                b.go_to(choice.region(way));
                let number = b.constant(byte, number);
                b.end_region(choice.region(way), &[number]);
            }
            let node = b.end_choice(choice);
            b.output(node, 0)
        }
        Use::DecideOnFirst => {
            let (first, flag) = (b.output(node, 0), b.output(node, 1));
            let choice = b.begin_choice(flag, 2);
            b.go_to(choice.region(1));
            let turned = b.value(Op::Not, &[first], result);
            b.end_region(choice.region(0), &[first]);
            b.end_region(choice.region(1), &[turned]);
            let node = b.end_choice(choice);
            b.output(node, 0)
        }
    };
    b.finish(&[returned, state]).to_owned()
}

/// The bits that the function of a case returns, and their type. `None` if the operation is not defined.
fn expected(case: &Case, held: [u64; 2]) -> Option<(u64, Number)> {
    let inputs = match case.form {
        Form::Parameters => held,
        Form::Same => [held[0]; 2],
        Form::NumberSecond(bits) => [held[0], bits],
        Form::NumberFirst(bits) => [bits, held[1]],
    };
    let outputs = compute(case.op, case.of, case.result, &inputs)?;
    Some(match case.usage {
        Use::Return(0) => (outputs[0], case.result),
        Use::Return(at) => (outputs[at], BOOL),
        Use::Decide(at) => ([100, 200][outputs[at] as usize], uint(1)),
        Use::DecideOnFirst if outputs[1] == 1 => (case.result.write(!case.result.read(outputs[0])), case.result),
        Use::DecideOnFirst => (outputs[0], case.result),
    })
}

/// The bits as a register holds them that a caller has filled: extended to 32 bits, and with anything above.
pub fn handed_over(number: Number, bits: u64) -> u64 {
    if number.size == 8 { bits } else { u64::from(number.read(bits) as u32) | 0x5A5A_5A5A << 32 }
}

fn cases(random: &mut Random) -> Vec<Case> {
    const SUMS: [Op; 6] = [Op::Add, Op::Sub, Op::Mul, Op::Div, Op::Rem, Op::And];
    const CHECKED: [Op; 3] = [Op::AddOverflow, Op::SubOverflow, Op::MulOverflow];
    const COMPARISONS: [Op; 6] = [Op::Eq, Op::Ne, Op::Lt, Op::Le, Op::Gt, Op::Ge];
    let mut cases = vec![];
    let mut add = |op: Op, of: Number, second: Number, result: Number, usages: &[Use]| {
        let mut forms = vec![Form::Parameters];
        if !matches!(op, Op::Neg | Op::Not | Op::Cast) {
            forms.extend(interesting(second, random).into_iter().map(Form::NumberSecond));
            forms.extend(interesting(of, random).into_iter().map(Form::NumberFirst));
            if of == second {
                forms.push(Form::Same);
            }
        }
        for (form, usage) in forms.into_iter().flat_map(|form| usages.iter().map(move |usage| (form, *usage))) {
            cases.push(Case { op, of, second, result, form, usage });
        }
    };
    for of in WHOLE {
        SUMS.into_iter().chain([Op::Or, Op::Xor]).for_each(|op| add(op, of, of, of, &[Use::Return(0)]));
        for op in CHECKED {
            let usages = [Use::Return(0), Use::Return(1), Use::Decide(1), Use::DecideOnFirst];
            add(op, of, of, of, &usages);
        }
        add(Op::Not, of, of, of, &[Use::Return(0)]);
        if of.kind.is_signed() {
            add(Op::Neg, of, of, of, &[Use::Return(0)]);
        }
        [Op::Shl, Op::Shr].into_iter().for_each(|op| add(op, of, uint(4), of, &[Use::Return(0)]));
        WHOLE.into_iter().for_each(|to| add(Op::Cast, of, of, to, &[Use::Return(0)]));
        [BOOL, CHAR].into_iter().for_each(|from| add(Op::Cast, from, from, of, &[Use::Return(0)]));
    }
    add(Op::Cast, uint(1), uint(1), CHAR, &[Use::Return(0)]);
    add(Op::Not, BOOL, BOOL, BOOL, &[Use::Return(0), Use::Decide(0)]);
    for op in [Op::And, Op::Or, Op::Xor] {
        add(op, BOOL, BOOL, BOOL, &[Use::Return(0), Use::Decide(0)]);
    }
    for of in WHOLE.into_iter().chain([BOOL, CHAR]) {
        COMPARISONS.into_iter().for_each(|op| add(op, of, of, BOOL, &[Use::Return(0), Use::Decide(0)]));
    }
    cases
}

#[test]
fn every_operation_on_every_type() {
    let mut random = Random::default();
    let cases = cases(&mut random);
    let graphs: Vec<Graph> = cases.iter().map(graph).collect();
    let mut numbers: HashMap<(TypeKind, u32), Vec<u64>> = HashMap::new();
    let (mut runs, mut wanted) = (vec![], vec![]);
    for (at, case) in cases.iter().enumerate() {
        check(&graphs[at].view()).unwrap();
        let mut of = |number: Number| {
            numbers.entry((number.kind, number.size)).or_insert_with(|| interesting(number, &mut random)).clone()
        };
        let (firsts, seconds) = match case.form {
            _ if matches!(case.op, Op::Neg | Op::Not | Op::Cast) => (of(case.of), vec![0]),
            Form::Parameters => (of(case.of), of(case.second)),
            Form::Same | Form::NumberSecond(_) => (of(case.of), vec![0]),
            Form::NumberFirst(_) => (vec![0], of(case.second)),
        };
        for held in firsts.iter().flat_map(|a| seconds.iter().map(|b| [*a, *b])) {
            if let Some(expected) = expected(case, held) {
                runs.push((at, vec![handed_over(case.of, held[0]), handed_over(case.second, held[1])]));
                wanted.push((expected, held));
            }
        }
    }
    assert!(runs.len() > 100_000, "there are {} runs", runs.len());
    for (set, registers) in register_sets() {
        let seen = run(&format!("numbers-{set}"), &graphs, &runs, &registers);
        for ((seen, ((bits, number), held)), (function, _)) in seen.into_iter().zip(&wanted).zip(&runs) {
            let End::Result(result) = seen.end else { panic!("{seen:?}") };
            // A caller may rely on 32 bits, however small the number is.
            let got = if number.size == 8 { result } else { result & 0xFFFF_FFFF };
            let whole = handed_over(*number, *bits);
            let whole = if number.size == 8 { whole } else { whole & 0xFFFF_FFFF };
            let Case { op, of, form, usage, .. } = cases[*function];
            assert_eq!(got, whole, "registers: {set}, {op:?} {of:?} {form:x?} {usage:?} with {held:x?}");
        }
    }
}
