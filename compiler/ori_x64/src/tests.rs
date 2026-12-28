//! Every instruction the assembler can write, read back by a decoder that knows nothing of it.

use iced_x86::{Decoder, DecoderOptions, Formatter, IntelFormatter, MemorySizeOptions, NumberBase};

use crate::asm::{Alu, Assembler, Condition, Place, Reg, Shift, Unary};
use crate::layout::{Code, Layout};

const NAMES: [[&str; 16]; 4] = [
    ["al", "cl", "dl", "bl", "spl", "bpl", "sil", "dil", "r8b", "r9b", "r10b", "r11b", "r12b", "r13b", "r14b", "r15b"],
    ["ax", "cx", "dx", "bx", "sp", "bp", "si", "di", "r8w", "r9w", "r10w", "r11w", "r12w", "r13w", "r14w", "r15w"],
    [
        "eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi", "r8d", "r9d", "r10d", "r11d", "r12d", "r13d", "r14d",
        "r15d",
    ],
    ["rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15"],
];
const SIZES: [u32; 4] = [1, 2, 4, 8];

fn name(register: Reg, size: u32) -> &'static str {
    NAMES[size.trailing_zeros() as usize][register.0 as usize]
}

fn place_name(place: Place, size: u32) -> String {
    let unit = ["byte", "word", "dword", "qword"][size.trailing_zeros() as usize];
    match place {
        Place::Register(register) => name(register, size).into(),
        Place::Stack(0) => format!("{unit} ptr [rsp]"),
        Place::Stack(above) => format!("{unit} ptr [rsp+{above}]"),
    }
}

fn read(bytes: &[u8]) -> Vec<String> {
    let mut formatter = IntelFormatter::new();
    formatter.options_mut().set_number_base(NumberBase::Decimal);
    formatter.options_mut().set_space_after_operand_separator(true);
    formatter.options_mut().set_memory_size_options(MemorySizeOptions::Always);
    formatter.options_mut().set_show_branch_size(false);
    formatter.options_mut().set_signed_immediate_operands(true);
    formatter.options_mut().set_use_pseudo_ops(false);
    let decoder = Decoder::new(64, bytes, DecoderOptions::NONE);
    let text = decoder.into_iter().map(|instruction| {
        assert!(!instruction.is_invalid(), "{bytes:02x?} is no instruction");
        let mut text = String::new();
        formatter.format(&instruction, &mut text);
        text
    });
    text.collect()
}

/// What is there when everything that has been written is arranged.
fn arrange(mut asm: Assembler) -> Vec<u8> {
    let mut code = Code::default();
    asm.finish();
    Layout::default().arrange(&asm, &mut code);
    code.view().bytes.to_vec()
}

fn check(expected: &str, write: impl FnOnce(&mut Assembler)) {
    let mut asm = Assembler::default();
    write(&mut asm);
    assert_eq!(read(&arrange(asm)), [expected]);
}

fn registers() -> impl Iterator<Item = Reg> + Clone {
    (0..16).map(Reg)
}

fn places() -> impl Iterator<Item = Place> + Clone {
    registers().map(Place::Register).chain([0, 8, 127, 128, 4096].map(Place::Stack))
}

#[test]
fn moves() {
    for size in [4, 8] {
        for (r, p) in registers().flat_map(|r| places().map(move |p| (r, p))) {
            check(&format!("mov {}, {}", name(r, size), place_name(p, size)), |a| a.load(size, r, p));
            check(&format!("mov {}, {}", place_name(p, size), name(r, size)), |a| a.store(size, p, r));
        }
    }
    for r in registers() {
        check(&format!("push {}", name(r, 8)), |a| a.push(r));
        check(&format!("pop {}", name(r, 8)), |a| a.pop(r));
        check(&format!("xor {0}, {0}", name(r, 4)), |a| a.clear(r));
        check(&format!("mov {}, 7", name(r, 4)), |a| a.set_register(4, r, 7));
        check(&format!("mov {}, -1", name(r, 4)), |a| a.set_register(4, r, -1));
        // Writing the lower half clears the upper one, so this is the shortest way to a large number without a sign.
        check(&format!("mov {}, -1", name(r, 4)), |a| a.set_register(8, r, 0xFFFF_FFFF));
        check(&format!("mov {}, -1", name(r, 8)), |a| a.set_register(8, r, -1));
        check(&format!("mov {}, 1311768467463790320", name(r, 8)), |a| a.set_register(8, r, 0x1234_5678_9ABC_DEF0));
    }
    check("mov dword ptr [rsp+8], 7", |a| a.set_stack(4, 8, 7));
    check("mov qword ptr [rsp+8], -7", |a| a.set_stack(8, 8, -7));
}

#[test]
fn arithmetic() {
    let ops = [
        (Alu::Add, "add"),
        (Alu::Or, "or"),
        (Alu::And, "and"),
        (Alu::Sub, "sub"),
        (Alu::Xor, "xor"),
        (Alu::Compare, "cmp"),
    ];
    for ((op, text), size) in ops.into_iter().flat_map(|op| SIZES.map(|size| (op, size))) {
        for (r, p) in registers().flat_map(|r| places().map(move |p| (r, p))) {
            check(&format!("{text} {}, {}", name(r, size), place_name(p, size)), |a| a.alu(op, size, r, p));
            check(&format!("{text} {}, {}", place_name(p, size), name(r, size)), |a| a.alu_to(op, size, p, r));
        }
        for p in places() {
            check(&format!("{text} {}, 5", place_name(p, size)), |a| a.alu_number(op, size, p, 5));
            if size > 1 {
                check(&format!("{text} {}, 300", place_name(p, size)), |a| a.alu_number(op, size, p, 300));
            }
        }
    }
    for size in [4, 8] {
        for (r, p) in registers().flat_map(|r| places().map(move |p| (r, p))) {
            let (r_name, p_name) = (name(r, size), place_name(p, size));
            check(&format!("imul {r_name}, {p_name}"), |a| a.multiply(size, r, p));
            check(&format!("imul {r_name}, {p_name}, 10"), |a| a.multiply_number(size, r, p, 10));
            check(&format!("imul {r_name}, {p_name}, 1000"), |a| a.multiply_number(size, r, p, 1000));
        }
        for p in places() {
            let ops = [
                (Unary::Not, "not"),
                (Unary::Negate, "neg"),
                (Unary::Multiply, "mul"),
                (Unary::Divide, "div"),
                (Unary::DivideSigned, "idiv"),
            ];
            for (op, text) in ops {
                check(&format!("{text} {}", place_name(p, size)), |a| a.unary(op, size, p));
            }
            for (op, text) in [(Shift::Left, "shl"), (Shift::Right, "shr"), (Shift::RightSigned, "sar")] {
                check(&format!("{text} {}, cl", place_name(p, size)), |a| a.shift(op, size, p));
                check(&format!("{text} {}, 3", place_name(p, size)), |a| a.shift_number(op, size, p, 3));
            }
        }
        for r in registers() {
            check(&format!("test {0}, {0}", name(r, size)), |a| a.test(size, r));
        }
    }
    check("cdq", |a| a.spread_sign(4));
    check("cqo", |a| a.spread_sign(8));
}

#[test]
fn extension_and_answers() {
    for (r, p) in registers().flat_map(|r| places().map(move |p| (r, p))) {
        for from in [1, 2] {
            let p = place_name(p, from);
            check(&format!("movzx {}, {p}", name(r, 4)), |a| a.extend(4, r, parse(&p, from), from, false));
            check(&format!("movsx {}, {p}", name(r, 4)), |a| a.extend(4, r, parse(&p, from), from, true));
            check(&format!("movsx {}, {p}", name(r, 8)), |a| a.extend(8, r, parse(&p, from), from, true));
        }
        check(&format!("mov {}, {}", name(r, 4), place_name(p, 4)), |a| a.extend(8, r, p, 4, false));
        check(&format!("movsxd {}, {}", name(r, 8), place_name(p, 4)), |a| a.extend(8, r, p, 4, true));
    }
    let conditions = [
        (Condition::OVERFLOW, "seto"),
        (Condition::BELOW, "setb"),
        (Condition::NOT_BELOW, "setae"),
        (Condition::EQUAL, "sete"),
        (Condition::NOT_EQUAL, "setne"),
        (Condition::NOT_ABOVE, "setbe"),
        (Condition::ABOVE, "seta"),
        (Condition::LESS, "setl"),
        (Condition::NOT_LESS, "setge"),
        (Condition::NOT_GREATER, "setle"),
        (Condition::GREATER, "setg"),
    ];
    for (r, (when, text)) in registers().flat_map(|r| conditions.map(|c| (r, c))) {
        check(&format!("{text} {}", name(r, 1)), |a| a.set_if(when, r));
    }
}

/// The place that a name stands for.
fn parse(text: &str, size: u32) -> Place {
    places().find(|p| place_name(*p, size) == text).expect("the name was made from a place")
}

#[test]
fn jumps_take_the_short_form_where_it_reaches() {
    for (between, expected) in [(127, 2), (128, 5)] {
        let mut asm = Assembler::default();
        let (start, end) = (asm.label(), asm.label());
        asm.bind(start);
        asm.jump_if(Condition::EQUAL, end);
        (0..between).for_each(|_| asm.spread_sign(4));
        asm.bind(end);
        asm.jump_if(Condition::EQUAL, start);
        asm.ret();
        let code = arrange(asm);
        let first = code.iter().position(|byte| *byte == 0x99).expect("there is code in between");
        assert_eq!(first, if expected == 2 { 2 } else { 6 });
        let text = read(&code);
        assert_eq!(text[0], format!("je {}", first + between));
        assert_eq!(text[1 + between], "je 0");
    }
}

#[test]
fn jumps_that_lead_nowhere_new_are_gone() {
    let mut asm = Assembler::default();
    let [far, next, over, end] = std::array::from_fn(|_| asm.label());
    // A jump to the next instruction.
    asm.jump(next);
    asm.bind(next);
    // A jump over a jump.
    asm.jump_if(Condition::LESS, over);
    asm.jump(far);
    asm.bind(over);
    asm.spread_sign(4);
    asm.bind(far);
    // A jump to a jump, and code that nothing leads to.
    asm.jump(end);
    asm.spread_sign(8);
    asm.bind(end);
    asm.ret();
    assert_eq!(read(&arrange(asm)), ["jge 3", "cdq", "ret"]);
}
