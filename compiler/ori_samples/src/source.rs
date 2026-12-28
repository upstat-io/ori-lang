//! Random programs as Rust source, to compare what two compilers make of them.
//!
//! They hold numbers of every size, conditions, branches, loops, labels, early exits, and calls with few and with many
//! arguments. Every one of them comes to an end: a loop counts its rounds, a function only calls those that stand before
//! it, and none may take more than a certain number of steps. Most sums are written so that they cannot overflow, and
//! now and then one is not. So each call runs in a process of its own, which ends right there if a check fails.

use std::mem;

use crate::Random;

/// How many steps a function may take in one call.
const MOST_STEPS: u64 = 200_000;
/// How many steps it counts for when a number is written.
const WRITING: u64 = 100;
/// How often a function is called, each time with other arguments.
const CALLS: usize = 3;

/// The program needs a module beside it that says how to write numbers, and how to try something in another process.
const HEAD: &str = "#![no_std]
#![no_main]
#![allow(warnings, arithmetic_overflow, overflowing_literals, unconditional_panic)]

mod shared;

use shared::{may_fail, show, survived};

macro_rules! attempt {
    ($call:expr) => {
        if may_fail() {
            show($call as i64);
            survived();
        }
    };
}
";

#[derive(Clone, Copy, PartialEq, Eq)]
struct Type {
    name: &'static str,
    bits: u32,
    is_signed: bool,
}

const BOOL: Type = Type { name: "bool", bits: 1, is_signed: false };

const NUMBERS: [Type; 10] = [
    Type { name: "i8", bits: 8, is_signed: true },
    Type { name: "u8", bits: 8, is_signed: false },
    Type { name: "i16", bits: 16, is_signed: true },
    Type { name: "u16", bits: 16, is_signed: false },
    Type { name: "i32", bits: 32, is_signed: true },
    Type { name: "u32", bits: 32, is_signed: false },
    Type { name: "i64", bits: 64, is_signed: true },
    Type { name: "u64", bits: 64, is_signed: false },
    Type { name: "isize", bits: 64, is_signed: true },
    Type { name: "usize", bits: 64, is_signed: false },
];

struct Function {
    name: String,
    parameters: Vec<Type>,
    result: Type,
    /// How many steps one call takes at most.
    steps: u64,
}

struct Variable {
    name: String,
    ty: Type,
    can_change: bool,
}

/// A loop or a block that the program can leave from inside.
struct Level {
    label: String,
    is_loop: bool,
    /// What it gives, if anything.
    gives: Option<Type>,
}

struct Writer<'r> {
    random: &'r mut Random,
    text: String,
    indent: usize,
    functions: Vec<Function>,
    /// Those that can be read at this place.
    variables: Vec<Variable>,
    levels: Vec<Level>,
    /// How often the program comes to this place at most in one call of the function.
    runs: u64,
    /// How many steps the function takes at most, up to this place.
    steps: u64,
    /// What the function gives.
    result: Type,
    /// How many names have been made up.
    names: usize,
}

/// A program with so many functions.
pub fn source(random: &mut Random, functions: usize) -> String {
    Versions::new(random, functions, 1).source(&vec![0; functions])
}

/// A program with several bodies for each function, any of which fits the others.
pub struct Versions {
    /// For each function, what comes before its body, and the bodies.
    functions: Vec<(String, Vec<String>)>,
    /// What comes behind the last function.
    end: String,
}

impl Versions {
    pub fn new(random: &mut Random, functions: usize, versions: usize) -> Versions {
        let mut writer = Writer {
            random,
            text: HEAD.to_string(),
            indent: 0,
            functions: vec![],
            variables: vec![],
            levels: vec![],
            runs: 1,
            steps: 0,
            result: BOOL,
            names: 0,
        };
        let functions = (0..functions).map(|_| writer.function(versions)).collect();
        writer.main();
        Versions { functions, end: writer.text }
    }

    /// The program in which each function has the body that is chosen for it.
    pub fn source(&self, chosen: &[usize]) -> String {
        let functions = self.functions.iter().zip(chosen);
        let mut text: String = functions.flat_map(|((head, bodies), at)| [&head[..], &bodies[*at]]).collect();
        text.push_str(&self.end);
        text
    }
}

impl Writer<'_> {
    fn line(&mut self, text: &str) {
        self.text.extend(std::iter::repeat_n("    ", self.indent));
        self.text.push_str(text);
        self.text.push('\n');
    }

    /// Writes a line that opens a block, what stands in it, and the line that closes it. What is declared inside is
    /// forgotten behind it.
    fn inside(&mut self, open: &str, close: &str, write: impl FnOnce(&mut Self)) {
        let known = self.variables.len();
        self.line(open);
        self.indent += 1;
        write(self);
        self.indent -= 1;
        self.line(close);
        self.variables.truncate(known);
    }

    fn is_one_in(&mut self, n: u64) -> bool {
        self.random.below(n) == 0
    }

    fn one_of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.random.below(all.len() as u64) as usize]
    }

    fn name(&mut self, kind: &str) -> String {
        self.names += 1;
        format!("{kind}{}", self.names)
    }

    fn ty(&mut self) -> Type {
        if self.is_one_in(6) { BOOL } else { self.one_of(&NUMBERS) }
    }

    /// Writes a function, and gives what comes before its body and so many bodies.
    fn function(&mut self, versions: usize) -> (String, Vec<String>) {
        let result = self.ty();
        let parameters: Vec<Type> = (0..self.random.below(10)).map(|_| self.ty()).collect();
        let name = format!("function{}", self.functions.len());
        self.result = result;
        let as_variable = |(at, ty): (usize, &Type)| (format!("p{at}"), *ty);
        for (name, ty) in parameters.iter().enumerate().map(as_variable) {
            let can_change = self.is_one_in(3);
            self.variables.push(Variable { name, ty, can_change });
        }
        let list = self.variables.iter().map(|parameter| {
            let Variable { name, ty, can_change } = parameter;
            format!("{}{name}: {}", if *can_change { "mut " } else { "" }, ty.name)
        });
        let head = format!("fn {name}({}) -> {} ", list.collect::<Vec<_>>().join(", "), result.name);
        self.line("");
        self.line("#[inline(never)]");
        self.text.push_str(&head);
        let head = mem::take(&mut self.text);
        let mut most_steps = 0;
        let bodies = (0..versions).map(|_| {
            (self.runs, self.steps) = (1, 0);
            self.inside("{", "}", |writer| {
                writer.statements(3);
                let last = writer.expression(result, 2);
                writer.line(&last);
            });
            most_steps = most_steps.max(self.steps + 1);
            mem::take(&mut self.text)
        });
        let bodies = bodies.collect();
        self.variables.clear();
        self.functions.push(Function { name, parameters, result, steps: most_steps });
        (head, bodies)
    }

    fn main(&mut self) {
        self.line("");
        self.line("#[unsafe(no_mangle)]");
        self.inside("extern \"C\" fn main() -> i32 {", "}", |writer| {
            for at in 0..writer.functions.len() {
                for _ in 0..CALLS {
                    let parameters = writer.functions[at].parameters.clone();
                    let arguments: Vec<String> = parameters.into_iter().map(|ty| writer.literal(ty)).collect();
                    writer.line(&format!("attempt!(function{at}({}));", arguments.join(", ")));
                }
            }
            writer.line("0");
        });
    }

    fn statements(&mut self, depth: u32) {
        (0..self.random.below(6)).for_each(|_| self.statement(depth));
    }

    fn statement(&mut self, depth: u32) {
        self.steps += self.runs;
        let kinds = if depth == 0 { 9 } else { 18 };
        match self.random.below(kinds) {
            0..=2 => self.declare(),
            3..=5 => self.change(),
            6 | 7 => self.write(),
            8 => self.leave(),
            9..=11 => self.branch(depth - 1),
            12 => self.declare_late(depth - 1),
            13..=15 => self.repeat(depth - 1),
            _ => self.block(depth - 1),
        }
    }

    fn declare(&mut self) {
        let (ty, can_change) = (self.ty(), !self.is_one_in(3));
        let value = self.expression(ty, 3);
        let name = self.name("v");
        self.line(&format!("let {}{name}: {} = {value};", if can_change { "mut " } else { "" }, ty.name));
        self.variables.push(Variable { name, ty, can_change });
    }

    /// Declares a variable that gets its value on each of two ways.
    fn declare_late(&mut self, depth: u32) {
        let ty = self.ty();
        let name = self.name("v");
        self.line(&format!("let {name}: {};", ty.name));
        let condition = self.expression(BOOL, 2);
        for open in [format!("if {condition} {{"), "else {".to_string()] {
            self.inside(&open, "}", |writer| {
                writer.statements(depth);
                let value = writer.expression(ty, 2);
                writer.line(&format!("{name} = {value};"));
            });
        }
        self.variables.push(Variable { name, ty, can_change: false });
    }

    fn change(&mut self) {
        let can_change: Vec<usize> = (0..self.variables.len()).filter(|at| self.variables[*at].can_change).collect();
        if can_change.is_empty() {
            return self.declare();
        }
        let at = self.one_of(&can_change);
        let (name, ty) = (self.variables[at].name.clone(), self.variables[at].ty);
        let shifts = if ty == BOOL { 0 } else { 3 };
        let text = match self.random.below(8 + shifts) {
            kind @ 0..=2 => {
                let operator = ["&", "|", "^"][kind as usize];
                format!("{name} {operator}= {};", self.expression(ty, 2))
            }
            kind @ (8 | 9) => format!("{name} {}= {};", ["<<", ">>"][kind as usize - 8], self.shift_amount(ty, 1)),
            10 => format!("{name} {}= {};", self.one_of(&["+", "-", "*"]), self.literal(ty)),
            _ => format!("{name} = {};", self.expression(ty, 3)),
        };
        self.line(&text);
    }

    fn write(&mut self) {
        if self.steps + WRITING * self.runs > MOST_STEPS {
            return self.change();
        }
        self.steps += WRITING * self.runs;
        let ty = self.ty();
        let value = self.expression(ty, 2);
        self.line(&format!("show({value} as i64);"));
    }

    /// Leaves a loop, a block or the function, or goes on with the next round. Mostly only under some condition.
    fn leave(&mut self) {
        let to = self.random.below(self.levels.len() as u64 + 1) as usize;
        let text = match self.levels.get(to) {
            None => format!("return {};", self.expression(self.result, 2)),
            Some(Level { label, is_loop, gives }) => {
                let (label, gives) = (label.clone(), *gives);
                if *is_loop && self.is_one_in(2) {
                    format!("continue {label};")
                } else {
                    let value = gives.map(|ty| self.expression(ty, 2)).unwrap_or_default();
                    format!("break {label} {value};")
                }
            }
        };
        if self.is_one_in(12) {
            return self.line(&text);
        }
        let condition = self.expression(BOOL, 2);
        self.inside(&format!("if {condition} {{"), "}", |writer| writer.line(&text));
    }

    fn branch(&mut self, depth: u32) {
        let condition = self.expression(BOOL, 3);
        self.inside(&format!("if {condition} {{"), "}", |writer| writer.statements(depth));
        if self.is_one_in(4) {
            let condition = self.expression(BOOL, 1);
            self.inside(&format!("else if {condition} {{"), "}", |writer| writer.statements(depth));
        }
        if self.is_one_in(2) {
            self.inside("else {", "}", |writer| writer.statements(depth));
        }
    }

    /// Declares what a loop or block gives, if it gives anything. The text goes in front of it.
    fn declare_given(&mut self, gives: Option<Type>) -> (String, Option<Variable>) {
        let Some(ty) = gives else { return (String::new(), None) };
        let name = self.name("v");
        (format!("let {name}: {} = ", ty.name), Some(Variable { name, ty, can_change: false }))
    }

    fn repeat(&mut self, depth: u32) {
        let rounds = 2 + self.random.below(6);
        if self.steps + self.runs * rounds * 8 > MOST_STEPS {
            return self.block(depth);
        }
        let (count, label) = (self.name("n"), self.name("'l"));
        self.line(&format!("let mut {count}: u32 = 0;"));
        self.variables.push(Variable { name: count.clone(), ty: NUMBERS[5], can_change: false });
        let runs = self.runs;
        self.runs *= rounds;
        if self.is_one_in(2) {
            let condition = if self.is_one_in(3) { format!(" && {}", self.expression(BOOL, 2)) } else { String::new() };
            self.levels.push(Level { label: label.clone(), is_loop: true, gives: None });
            self.inside(&format!("{label}: while {count} < {rounds}{condition} {{"), "}", |writer| {
                writer.line(&format!("{count} += 1;"));
                writer.statements(depth);
            });
        } else {
            let gives = self.is_one_in(2).then(|| self.ty());
            let (declaration, given) = self.declare_given(gives);
            self.levels.push(Level { label: label.clone(), is_loop: true, gives });
            self.inside(&format!("{declaration}{label}: loop {{"), "};", |writer| {
                let value = gives.map(|ty| writer.expression(ty, 1)).unwrap_or_default();
                writer.line(&format!("{count} += 1;"));
                writer.line(&format!("if {count} > {rounds} {{ break {label} {value}; }}"));
                writer.statements(depth);
            });
            self.variables.extend(given);
        }
        self.levels.pop();
        self.runs = runs;
    }

    fn block(&mut self, depth: u32) {
        let label = self.name("'l");
        let gives = self.is_one_in(2).then(|| self.ty());
        let (declaration, given) = self.declare_given(gives);
        self.levels.push(Level { label: label.clone(), is_loop: false, gives });
        self.inside(&format!("{declaration}{label}: {{"), "};", |writer| {
            writer.statements(depth);
            if let Some(ty) = gives {
                let value = writer.expression(ty, 2);
                writer.line(&value);
            }
        });
        self.levels.pop();
        self.variables.extend(given);
    }

    /// Always stands in parentheses if it has several parts, so that it can be part of any other.
    fn expression(&mut self, ty: Type, depth: u32) -> String {
        if depth == 0 || self.is_one_in(5) {
            return self.leaf(ty);
        }
        let depth = depth - 1;
        match self.random.below(12) {
            0 => {
                let condition = self.expression(BOOL, depth);
                let (yes, no) = (self.expression(ty, depth), self.expression(ty, depth));
                format!("(if {condition} {{ {yes} }} else {{ {no} }})")
            }
            1 => self.call(ty),
            2 => {
                let (name, own) = (self.name("v"), self.ty());
                let value = self.expression(own, depth);
                self.variables.push(Variable { name: name.clone(), ty: own, can_change: false });
                let result = self.expression(ty, depth);
                self.variables.pop();
                format!("({{ let {name}: {} = {value}; {result} }})", own.name)
            }
            _ if ty == BOOL => self.condition(depth),
            3 => {
                let from = self.ty();
                format!("({} as {})", self.expression(from, depth), ty.name)
            }
            4 => format!("({} as char as {})", self.expression(NUMBERS[1], depth), ty.name),
            _ => self.sum(ty, depth),
        }
    }

    fn condition(&mut self, depth: u32) -> String {
        let kind = self.random.below(10);
        let (operators, ty): (&[&str], Type) = match kind {
            0 => return format!("(!{})", self.expression(BOOL, depth)),
            1..=3 => (&["&&", "||"], BOOL),
            4 => (&["&", "|", "^", "==", "!="], BOOL),
            _ => (&["==", "!=", "<", "<=", ">", ">="], self.one_of(&NUMBERS)),
        };
        let (one, other) = (self.expression(ty, depth), self.expression(ty, depth));
        format!("({one} {} {other})", self.one_of(operators))
    }

    fn sum(&mut self, ty: Type, depth: u32) -> String {
        let (one, other) = (self.expression(ty, depth), self.expression(ty, depth));
        let is_careless = self.is_one_in(12);
        match self.random.below(12) {
            kind @ 0..=2 => format!("({one} {} {other})", ["&", "|", "^"][kind as usize]),
            3 => format!("(!{one})"),
            kind @ (4 | 5) => format!("({one} {} {})", ["<<", ">>"][kind as usize - 4], self.shift_amount(ty, depth)),
            _ if is_careless && ty.is_signed && self.is_one_in(3) => format!("(-{one})"),
            _ if is_careless => format!("({one} {} {other})", self.one_of(&["+", "-", "*", "/", "%"])),
            6 | 7 => format!("(({one} >> 1) + ({other} >> 1))"),
            8 if ty.is_signed => format!("(({one} >> 1) - ({other} >> 1))"),
            // Whatever has all the bits of another number is not smaller.
            8 => format!("({{ let less = {other}; ({one} | less) - less }})"),
            9 => format!("(({one} & 7) * ({other} & 7))"),
            10 if ty.is_signed => format!("(-({one} >> 1))"),
            // Neither can the divisor be zero, nor the smallest number be divided by minus one.
            _ => format!("(({one} >> 1) {} ({other} | 1))", self.one_of(&["/", "%"])),
        }
    }

    /// By how much a number of this type can be shifted.
    fn shift_amount(&mut self, ty: Type, depth: u32) -> String {
        let own = self.one_of(&NUMBERS);
        let amount = self.expression(own, depth);
        if self.is_one_in(24) { amount } else { format!("({amount} & {})", ty.bits - 1) }
    }

    fn call(&mut self, ty: Type) -> String {
        let is_fit =
            |function: &Function| function.result == ty && self.steps + self.runs * function.steps <= MOST_STEPS;
        let fit: Vec<usize> = (0..self.functions.len()).filter(|at| is_fit(&self.functions[*at])).collect();
        if fit.is_empty() {
            return self.leaf(ty);
        }
        let at = self.one_of(&fit);
        self.steps += self.runs * self.functions[at].steps;
        let parameters = self.functions[at].parameters.clone();
        let arguments: Vec<String> = parameters.into_iter().map(|ty| self.expression(ty, 1)).collect();
        format!("{}({})", self.functions[at].name, arguments.join(", "))
    }

    fn leaf(&mut self, ty: Type) -> String {
        let is_fit = |at: &usize| self.variables[*at].ty == ty;
        let fit: Vec<usize> = (0..self.variables.len()).filter(is_fit).collect();
        if !fit.is_empty() && !self.is_one_in(4) {
            let at = self.one_of(&fit);
            return self.variables[at].name.clone();
        }
        if ty != BOOL && !self.variables.is_empty() && !self.is_one_in(3) {
            let at = self.random.below(self.variables.len() as u64) as usize;
            return format!("({} as {})", self.variables[at].name, ty.name);
        }
        self.literal(ty)
    }

    /// Often one of the numbers where something changes: around zero, and at both ends of the type.
    fn literal(&mut self, ty: Type) -> String {
        if ty == BOOL {
            return self.is_one_in(2).to_string();
        }
        let highest_bit = 1u64 << (ty.bits - 1);
        let random = self.random.below(u64::MAX);
        let bits = match self.random.below(8) {
            0 => 0,
            1 => 1,
            2 => u64::MAX,
            3 => highest_bit,
            4 => highest_bit - 1,
            5 => random % 100,
            _ => random,
        };
        let unused = 64 - ty.bits;
        if !ty.is_signed {
            return format!("{}{}", bits << unused >> unused, ty.name);
        }
        match (bits << unused) as i64 >> unused {
            number if number < 0 => format!("({number}{})", ty.name),
            number => format!("{number}{}", ty.name),
        }
    }
}
