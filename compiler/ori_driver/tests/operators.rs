//! An operator means the same to ori as to rustc, whatever its operands are.
//!
//! Each function of the programs that are made here has one operator in it, and its result goes into a variable of a type
//! that cannot hold it. So there is a message about every one of them: it tells the type of the result if the operands
//! fit, and what is wrong with them if they do not.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

mod support;

use ori_samples::Random;
use support::{Folder, Verdict, for_each, messages, sorted};

/// Operators with two operands, their trait and its method.
const BINARY: [(&str, &str, &str); 26] = [
    ("+", "Add", "add"),
    ("-", "Sub", "sub"),
    ("*", "Mul", "mul"),
    ("/", "Div", "div"),
    ("%", "Rem", "rem"),
    ("^", "BitXor", "bitxor"),
    ("&", "BitAnd", "bitand"),
    ("|", "BitOr", "bitor"),
    ("<<", "Shl", "shl"),
    (">>", "Shr", "shr"),
    ("==", "PartialEq", "eq"),
    ("!=", "PartialEq", "eq"),
    ("<", "PartialOrd", "partial_cmp"),
    ("<=", "PartialOrd", "partial_cmp"),
    (">", "PartialOrd", "partial_cmp"),
    (">=", "PartialOrd", "partial_cmp"),
    ("+=", "AddAssign", "add_assign"),
    ("-=", "SubAssign", "sub_assign"),
    ("*=", "MulAssign", "mul_assign"),
    ("/=", "DivAssign", "div_assign"),
    ("%=", "RemAssign", "rem_assign"),
    ("^=", "BitXorAssign", "bitxor_assign"),
    ("&=", "BitAndAssign", "bitand_assign"),
    ("|=", "BitOrAssign", "bitor_assign"),
    ("<<=", "ShlAssign", "shl_assign"),
    (">>=", "ShrAssign", "shr_assign"),
];

const PARAMETERS: &str = "mut byte: u8, mut int: i32, mut long: i64, mut real: f64, \
    mut flag: bool, mut letter: char, mut near: &i32, mut own: Own";

const OPERANDS: [&str; 45] = [
    // The parameters.
    "byte",
    "int",
    "long",
    "real",
    "flag",
    "letter",
    "near",
    "own",
    // What is written down, with and without its type.
    "1",
    "300",
    "1i32",
    "b'a'",
    "1.5",
    "1.5f32",
    "true",
    "'a'",
    "\"text\"",
    // Other things that have a name.
    "LIMIT",
    "SETTING",
    "limit()",
    "own_limit()",
    "never()",
    "missing",
    // Operators inside of operators.
    "int as u8",
    "int as i64",
    "-1",
    "-byte",
    "-int",
    "!1",
    "!flag",
    "1 + 1",
    "int + 1",
    "1 + long",
    "byte << long",
    "int + byte",
    "int < 1",
    "int < byte",
    "int < missing",
    "flag && flag",
    "limit(1)",
    // What is only known once it has been looked at.
    "{ int }",
    "if flag { 1 } else { 2 }",
    "byte.into()",
    "near.clone()",
    "return",
];

/// What the functions use. `Own` can stand on the left of the operator, and on the right of an `i64`.
const BEGINNING: &str = "
#![no_std]
#![no_main]
#![allow(unused_assignments, unused_mut, unused_variables)]

use core::cmp::Ordering;
use core::ops::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[derive(Clone, Copy)]
struct Own;

const LIMIT: i32 = 10;
static SETTING: u8 = 10;

fn limit() -> i32 {
    LIMIT
}

fn own_limit() -> Own {
    Own
}

fn never() -> ! {
    loop {}
}
";

fn implementations(of: &str, method: &str) -> String {
    let compare = |on: &str, with: &str| {
        format!("impl PartialEq<{with}> for {on} {{ fn eq(&self, _: &{with}) -> bool {{ true }} }}\n")
    };
    let one = |on: &str, with: &str| match of {
        "PartialEq" => compare(on, with),
        "PartialOrd" => {
            let order = format!("fn partial_cmp(&self, _: &{with}) -> Option<Ordering> {{ None }}");
            format!("{}impl PartialOrd<{with}> for {on} {{ {order} }}\n", compare(on, with))
        }
        _ if of.ends_with("Assign") => {
            format!("impl {of}<{with}> for {on} {{ fn {method}(&mut self, _: {with}) {{}} }}\n")
        }
        _ => format!("impl {of}<{with}> for {on} {{ type Output = u8; fn {method}(self, _: {with}) -> u8 {{ 0 }} }}\n"),
    };
    one("Own", "u8") + &one("i64", "Own")
}

/// A function with one operator in it.
fn function(number: usize, result: &str, operator: &str) -> String {
    format!("fn f{number}({PARAMETERS}) {{ let result: {result} = {operator}; }}\n")
}

fn compare(name: &str, source: String, folder: &Folder) -> Result<(), String> {
    let path = folder.file(&format!("{name}.rs"));
    std::fs::write(&path, source).unwrap();
    // What ori cannot do yet it says about the functions around those that are made here. The last message counts all.
    let is_compared = |message: &String| {
        !message.starts_with("error: ori does not support ") && !message.starts_with("error: aborting ")
    };
    let [ours, theirs] = messages(&path, folder, Verdict::Refused).map(|mut messages| {
        messages.retain(is_compared);
        sorted(&messages)
    });
    if ours == theirs {
        return Ok(());
    }
    let first = ours.iter().zip(&theirs).find(|(ours, theirs)| ours != theirs);
    Err(format!("ori has {} messages and rustc {}. The first that differs:\n{first:#?}", ours.len(), theirs.len()))
}

#[test]
fn operators_with_two_operands() {
    let folder = Folder::new("operators-binary");
    let operators: Vec<_> = BINARY.into_iter().enumerate().collect();
    let pairs = || OPERANDS.iter().flat_map(|left| OPERANDS.map(|right| (left, right))).enumerate();
    for_each(&operators, |(at, (operator, of, method))| {
        let result = if operator.ends_with('=') && of.ends_with("Assign") { "bool" } else { "()" };
        let functions =
            pairs().map(|(number, (left, right))| function(number, result, &format!("({left}) {operator} ({right})")));
        let source = [BEGINNING.to_string(), implementations(of, method)].into_iter().chain(functions).collect();
        compare(&format!("{method}-{at}"), source, &folder).map_err(|problem| format!("{operator}: {problem}"))
    });
}

/// Operators inside of each other, nearly all on numbers of the same type. The types of two variables are still open.
fn nested(random: &mut Random) -> String {
    const FITTING: [&str; 8] = ["int", "open", "other", "1", "1i32", "LIMIT", "limit()", "byte as i32"];
    const OTHERS: [&str; 12] =
        ["byte", "long", "real", "flag", "1.5", "near", "own", "missing", "limit(1)", "int < 1", "{ int }", "return"];
    const OPERATORS: [&str; 10] = ["+", "-", "*", "/", "%", "^", "&", "|", "<<", ">>"];
    let end = |random: &mut Random| match random.below(40) {
        0 => OTHERS[random.below(OTHERS.len() as u64) as usize],
        _ => FITTING[random.below(FITTING.len() as u64) as usize],
    };
    let mut whole = end(random).to_string();
    for _ in 0..random.below(30) {
        let operator = OPERATORS[random.below(OPERATORS.len() as u64) as usize];
        whole = match random.below(10) {
            0 => format!("-({whole})"),
            1 => format!("!({whole})"),
            2 => format!("({whole}) {operator} ({})", end(random)),
            _ => format!("({}) {operator} ({whole})", end(random)),
        };
    }
    format!("{{ let open = 1; let other = 2; {whole} }}")
}

#[test]
fn operators_inside_of_operators() {
    let folder = Folder::new("operators-nested");
    let mut random = Random::default();
    let programs: Vec<Vec<String>> = (0..8).map(|_| (0..500).map(|_| nested(&mut random)).collect()).collect();
    let programs: Vec<_> = programs.into_iter().enumerate().collect();
    for_each(&programs, |(at, program)| {
        let functions = program.iter().enumerate().map(|(number, operator)| function(number, "()", operator));
        let source = [BEGINNING.to_string()].into_iter().chain(functions).collect();
        compare(&format!("nested-{at}"), source, &folder)
    });
}

#[test]
fn operators_with_one_operand() {
    let folder = Folder::new("operators-unary");
    let all = ["-", "!"].iter().flat_map(|operator| OPERANDS.map(|operand| format!("{operator}({operand})")));
    let functions = all.enumerate().map(|(number, operator)| function(number, "()", &operator));
    let source = [BEGINNING.to_string()].into_iter().chain(functions).collect();
    compare("unary", source, &folder).unwrap();
}
