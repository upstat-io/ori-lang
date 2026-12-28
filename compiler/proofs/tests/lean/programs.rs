//! Random programs that use everything a graph can hold: all operations on numbers of all types, choices between any number
//! of ways, loops that end and some that do not, values that are not defined, and functions that call each other, call out of
//! the program and end it.

use fastrand::Rng;
use ori_eval::{Machine, Trouble};
use ori_graph::{Builder, Graph, Number, Op, Type, TypeKind, Value};

use crate::cases::bits_like;

const BOOL: Number = Number { kind: TypeKind::Bool, size: 1 };
const CHAR: Number = Number { kind: TypeKind::Char, size: 4 };
/// What a shift takes, and what a loop counts in.
const COUNT: Number = Number { kind: TypeKind::Uint, size: 4 };
const LARGE: Number = Number { kind: TypeKind::Uint, size: 8 };
const TYPES: [Number; 8] = [
    Number { kind: TypeKind::Uint, size: 1 },
    Number { kind: TypeKind::Int, size: 1 },
    Number { kind: TypeKind::Int, size: 2 },
    COUNT,
    Number { kind: TypeKind::Int, size: 4 },
    LARGE,
    Number { kind: TypeKind::Int, size: 8 },
    BOOL,
];

/// A function of a program as others see it.
struct Signature {
    symbol: String,
    takes: Vec<Number>,
    gives: Number,
}

pub struct Program {
    pub functions: Vec<(String, Graph)>,
    /// What the first function is called with.
    pub arguments: Vec<u64>,
}

impl Program {
    pub fn random(random: &mut Rng) -> Program {
        let signatures: Vec<Signature> = (0..random.usize(1..5))
            .map(|at| Signature {
                symbol: format!("f{at}"),
                takes: (0..random.usize(0..4)).map(|_| any(random, &TYPES)).collect(),
                gives: any(random, &TYPES),
            })
            .collect();
        let arguments = signatures[0].takes.iter().map(|of| bits_like(random, *of)).collect();
        let functions =
            signatures.iter().map(|own| (own.symbol.clone(), Make::function(random, &signatures, own))).collect();
        Program { functions, arguments }
    }

    /// How a call of the first function ends, in the same words as Lean's.
    pub fn run(&self, steps: u64, depth: u32) -> String {
        let functions = self.functions.iter().map(|(symbol, graph)| (&**symbol, graph.view()));
        let mut machine = Machine::new(functions, World::default(), steps);
        machine.depth = depth;
        let ended = machine.call(&self.functions[0].0, &self.arguments);
        let (log, left) = (machine.world.words(), machine.steps);
        match ended {
            Ok(Some(bits)) => format!("gives {bits} {left} {log}"),
            Ok(None) => format!("gives nothing {left} {log}"),
            Err(Trouble::Abort) => format!("abort {log}"),
            Err(Trouble::Unknown(symbol)) => format!("unknown {symbol} {log}"),
            Err(Trouble::Undefined(_)) => "undefined".into(),
            Err(Trouble::Steps) => "steps".into(),
            Err(Trouble::Depth) => "depth".into(),
        }
    }
}

/// Writes down what is asked of it. What it answers to `mix` depends on all that has been asked before.
#[derive(Default)]
struct World(Vec<(String, Vec<u64>)>);

impl ori_eval::World for World {
    fn call(&mut self, symbol: &str, arguments: &[u64]) -> Option<u64> {
        if !["log", "mix"].contains(&symbol) {
            return None;
        }
        self.0.push((symbol.into(), arguments.into()));
        let asked = self.0.iter().flat_map(|(_, arguments)| arguments);
        let mixed = asked.fold(0_u64, |mixed, word| mixed.wrapping_mul(31).wrapping_add(*word).wrapping_add(1));
        Some(if symbol == "mix" { mixed } else { 0 })
    }
}

impl World {
    fn words(&self) -> String {
        let mut words = vec![self.0.len().to_string()];
        for (symbol, arguments) in &self.0 {
            words.extend([symbol.clone(), arguments.len().to_string()]);
            words.extend(arguments.iter().map(u64::to_string));
        }
        words.join(" ")
    }
}

fn any<T: Copy>(random: &mut Rng, from: &[T]) -> T {
    from[random.usize(..from.len())]
}

/// A function that is being made.
struct Make<'r> {
    random: &'r mut Rng,
    builder: Builder,
    signatures: &'r [Signature],
    /// The numbers that can be seen from here.
    seen: Vec<Value>,
    state: Value,
}

impl Make<'_> {
    fn function(random: &mut Rng, signatures: &[Signature], own: &Signature) -> Graph {
        let mut builder = Builder::new();
        let mut parameter = |of: &Number| {
            let ty = builder.ty(of.kind, of.size, "", &[]);
            builder.parameter(ty)
        };
        let seen = own.takes.iter().map(&mut parameter).collect();
        let state = parameter(&Number { kind: TypeKind::State, size: 0 });
        let mut make = Make { random, builder, signatures, seen, state };
        make.block(3);
        let result = if make.random.u8(..12) > 0 {
            make.number(own.gives)
        } else {
            let ty = make.ty(own.gives);
            make.builder.value(Op::Undef, &[], ty)
        };
        let state = make.state;
        make.builder.finish(&[result, state]).to_owned()
    }

    fn ty(&mut self, of: Number) -> Type {
        self.builder.ty(of.kind, of.size, "", &[])
    }

    /// A number of this type: one that can be seen, or a new constant.
    fn number(&mut self, of: Number) -> Value {
        let fit: Vec<Value> = self.seen.iter().copied().filter(|value| self.builder.number(*value) == of).collect();
        if !fit.is_empty() && self.random.u8(..5) > 0 {
            return any(self.random, &fit);
        }
        let bits = bits_like(self.random, of);
        let ty = self.ty(of);
        self.builder.constant(ty, of.write(of.read(bits)))
    }

    fn numbers(&mut self, most: usize) -> Vec<Number> {
        (0..self.random.usize(..=most)).map(|_| any(self.random, &TYPES)).collect()
    }

    /// Adds a node and lets the numbers that it gives be seen.
    fn node(&mut self, op: Op, inputs: &[Value], gives: &[Number]) {
        let types: Vec<Type> = gives.iter().map(|of| self.ty(*of)).collect();
        let node = self.builder.node(op, 0, inputs, &types);
        self.seen.extend(self.builder.outputs(node));
    }

    fn block(&mut self, depth: u32) {
        for _ in 0..self.random.usize(..6) {
            self.step(depth);
        }
    }

    fn step(&mut self, depth: u32) {
        let nested = if depth > 0 { 5 } else { 0 };
        match self.random.u8(..14 + nested) {
            0..=7 => self.operation(),
            8 => {
                let (from, to) = (any(self.random, &[TYPES.as_slice(), &[CHAR]].concat()), any(self.random, &TYPES));
                let input = self.number(from);
                self.node(Op::Cast, &[input], &[to]);
            }
            9 if self.random.bool() => {
                let of = any(self.random, &TYPES);
                self.node(Op::Undef, &[], &[of]);
            }
            10 if depth < 3 && self.random.u8(..3) == 0 => {
                let state = self.builder.state_type();
                let node = self.builder.node(Op::Abort, 0, &[self.state], &[state]);
                self.state = self.builder.output(node, 0);
            }
            14..=16 => self.choice(depth - 1),
            17 | 18 => self.rounds(depth - 1),
            _ => self.call(),
        }
    }

    fn operation(&mut self) {
        let of = any(self.random, &TYPES);
        let (first, second) = (self.number(of), self.number(of));
        let both = [first, second];
        let compared = [Op::Eq, Op::Ne, Op::Lt, Op::Le, Op::Gt, Op::Ge];
        match self.random.u8(..8) {
            0 if of.kind == TypeKind::Int => self.node(Op::Neg, &[first], &[of]),
            1 => self.node(Op::Not, &[first], &[of]),
            2 if of != BOOL => {
                let by = self.number(COUNT);
                let op = any(self.random, &[Op::Shl, Op::Shr]);
                self.node(op, &[first, by], &[of]);
            }
            3 if of != BOOL => {
                let op = any(self.random, &[Op::AddOverflow, Op::SubOverflow, Op::MulOverflow]);
                self.node(op, &both, &[of, BOOL]);
            }
            4 => {
                let op = any(self.random, &[Op::And, Op::Or, Op::Xor]);
                self.node(op, &both, &[of]);
            }
            5 | 6 if of != BOOL => {
                let op = any(self.random, &[Op::Add, Op::Sub, Op::Mul, Op::Div, Op::Rem]);
                self.node(op, &both, &[of]);
            }
            _ => {
                let op = any(self.random, &compared);
                self.node(op, &both, &[BOOL]);
            }
        }
    }

    /// Calls a function of the program, one of the world, or one that nobody knows.
    fn call(&mut self) {
        let (symbol, takes, gives) = match self.random.u8(..16) {
            0..=6 => ("mix".to_string(), self.numbers(3), Some(LARGE)),
            7..=11 => ("log".to_string(), self.numbers(2), None),
            12 if self.random.bool() => ("gone".to_string(), vec![], Some(BOOL)),
            _ => {
                let one = &self.signatures[self.random.usize(..self.signatures.len())];
                (one.symbol.clone(), one.takes.clone(), Some(one.gives))
            }
        };
        let mut inputs: Vec<Value> = takes.iter().map(|of| self.number(*of)).collect();
        let result = match gives {
            Some(of) => self.ty(of),
            None => self.builder.ty(TypeKind::Tuple, 0, "", &[]),
        };
        let parts: Vec<Type> = inputs.iter().map(|value| self.builder.type_of(*value)).chain([result]).collect();
        let ty = self.builder.ty(TypeKind::Function, 0, &symbol, &parts);
        inputs.insert(0, self.builder.context(&symbol, ty));
        inputs.push(self.state);
        let state = self.builder.state_type();
        let node = self.builder.node(Op::Call, 0, &inputs, &[result, state]);
        self.state = self.builder.output(node, 1);
        if gives.is_some() {
            self.seen.push(self.builder.output(node, 0));
        }
    }

    fn choice(&mut self, depth: u32) {
        let (selector, regions) = if self.random.bool() {
            (self.number(BOOL), 2)
        } else {
            let (regions, held) = (self.random.usize(2..5), self.number(COUNT));
            let ty = self.ty(COUNT);
            let count = self.builder.constant(ty, regions as u64);
            // Now and then nobody makes sure that there is such a region.
            let is_sure = self.random.u8(..10) > 0;
            (if is_sure { self.builder.value(Op::Rem, &[held, count], ty) } else { held }, regions)
        };
        let gives = self.numbers(3);
        let choice = self.builder.begin_choice(selector, regions);
        let (outside, before) = (self.seen.len(), self.state);
        for at in 0..regions {
            self.builder.go_to(choice.region(at));
            self.block(depth);
            let mut results: Vec<Value> = gives.iter().map(|of| self.number(*of)).collect();
            results.push(self.state);
            self.builder.end_region(choice.region(at), &results);
            self.seen.truncate(outside);
            self.state = before;
        }
        let node = self.builder.end_choice(choice);
        let outputs: Vec<Value> = self.builder.outputs(node).collect();
        self.take(&outputs);
    }

    fn rounds(&mut self, depth: u32) {
        let count = self.ty(COUNT);
        let others = self.numbers(2);
        let mut start = vec![self.builder.constant(count, 0)];
        start.extend(others.iter().map(|of| self.number(*of)).collect::<Vec<_>>());
        start.push(self.state);
        let outside = self.seen.len();
        let body = self.builder.begin_loop(&start);
        let arguments: Vec<Value> = body.args().collect();
        self.take(&arguments);
        self.block(depth);

        let (one, most) = (self.builder.constant(count, 1), self.random.u64(..5));
        let mut next = vec![self.builder.value(Op::Add, &[arguments[0], one], count)];
        let most = self.builder.constant(count, most);
        let boolean = self.builder.bool_type();
        // Now and then nobody makes sure that it ends.
        let again = if self.random.u8(..12) > 0 {
            self.builder.value(Op::Lt, &[next[0], most], boolean)
        } else {
            self.number(BOOL)
        };
        next.extend(others.iter().map(|of| self.number(*of)).collect::<Vec<_>>());
        next.push(self.state);
        // Some values only matter once the loop is over.
        let last: Vec<Value> = self.numbers(2).iter().map(|of| self.number(*of)).collect();
        let node = self.builder.end_loop(body, again, &next, &last);
        let outputs: Vec<Value> = self.builder.outputs(node).collect();
        self.seen.truncate(outside);
        let (carried, last) = outputs.split_at(next.len());
        self.take(carried);
        self.seen.extend(last);
    }

    /// Goes on with these values, of which the last is the state.
    fn take(&mut self, values: &[Value]) {
        let (state, numbers) = values.split_last().expect("the state is there");
        self.seen.extend(numbers);
        self.state = *state;
    }
}
