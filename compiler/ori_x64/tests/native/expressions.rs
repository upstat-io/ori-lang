//! Random calculations on numbers of all types, with many of them needed at the same time, and with choices, loops and
//! calls in between.

use ori_eval::{Machine, World};
use ori_graph::{Builder, Graph, Number, Op, TypeKind, Value, check};
use ori_samples::Random;

use crate::driver::{End, Seen, register_sets, run};
use crate::numbers::{BOOL, WHOLE, handed_over, type_of, uint};

const PARAMETERS: usize = 8;

/// The functions of the driver, as the evaluator sees them.
#[derive(Default)]
struct Log(Vec<u32>);

impl World for Log {
    fn call(&mut self, symbol: &str, arguments: &[u64]) -> Option<u64> {
        match symbol {
            "log" => {
                self.0.push(arguments[0] as u32);
                Some(0)
            }
            "mix" => {
                let factors = [1, 3, 5, 7, 11, 13, 17, 19];
                Some(factors.iter().zip(arguments).fold(0, |sum, (by, a)| sum.wrapping_add(a.wrapping_mul(*by))))
            }
            _ => None,
        }
    }
}

struct Make<'r> {
    b: Builder,
    random: &'r mut Random,
    /// What can be used here, with its type.
    known: Vec<(Value, Number)>,
    state: Value,
}

impl Make<'_> {
    fn number(&mut self) -> Number {
        WHOLE[self.random.below(8) as usize]
    }

    /// A value of this type: one that is there, a converted one, or a number.
    fn any(&mut self, number: Number) -> Value {
        let ty = type_of(&mut self.b, number);
        let fitting: Vec<Value> = self.known.iter().filter(|(_, n)| *n == number).map(|(v, _)| *v).collect();
        if !fitting.is_empty() && self.random.below(4) > 0 {
            return fitting[self.random.below(fitting.len() as u64) as usize];
        }
        if number != BOOL && self.random.below(3) > 0 {
            let (value, _) = self.known[self.random.below(self.known.len() as u64) as usize];
            return self.b.value(Op::Cast, &[value], ty);
        }
        let bits = [self.random.below(u64::MAX), self.random.below(5), u64::MAX][self.random.below(3) as usize];
        self.b.constant(ty, if number == BOOL { bits & 1 } else { number.write(bits.into()) })
    }

    fn keep(&mut self, value: Value, number: Number) {
        self.known.push((value, number));
    }

    fn call(&mut self, symbol: &str, arguments: &[Value]) -> Value {
        let result = match symbol {
            "mix" => type_of(&mut self.b, uint(8)),
            _ => self.b.ty(TypeKind::Tuple, 0, "", &[]),
        };
        let parts: Vec<_> = arguments.iter().map(|a| self.b.type_of(*a)).chain([result]).collect();
        let ty = self.b.ty(TypeKind::Function, 0, symbol, &parts);
        let function = self.b.context(symbol, ty);
        let state = self.b.state_type();
        let inputs = [&[function], arguments, &[self.state]].concat();
        let node = self.b.node(Op::Call, 0, &inputs, &[result, state]);
        self.state = self.b.output(node, 1);
        self.b.output(node, 0)
    }

    fn step(&mut self, depth: u32) {
        let number = self.number();
        let ty = type_of(&mut self.b, number);
        let boolean = self.b.bool_type();
        match self.random.below(if depth == 0 { 12 } else { 16 }) {
            0..=4 => {
                let op = [Op::Add, Op::Sub, Op::Mul, Op::And, Op::Or, Op::Xor][self.random.below(6) as usize];
                let inputs = [self.any(number), self.any(number)];
                let value = self.b.value(op, &inputs, ty);
                self.keep(value, number);
            }
            5 => {
                let op = if number.kind.is_signed() && self.random.below(2) == 0 { Op::Neg } else { Op::Not };
                let input = self.any(number);
                let value = self.b.value(op, &[input], ty);
                self.keep(value, number);
            }
            6 => {
                let inputs = [self.any(number), self.any(uint(4))];
                let value = self.b.value([Op::Shl, Op::Shr][self.random.below(2) as usize], &inputs, ty);
                self.keep(value, number);
            }
            7 => {
                // Neither zero nor minus one.
                let (a, by) = (self.any(number), self.any(number));
                let largest = self.b.constant(ty, number.write(number.smallest() + (1 << number.bits()) - 1));
                let one = self.b.constant(ty, 1);
                let by = self.b.value(Op::And, &[by, largest], ty);
                let by = self.b.value(Op::Or, &[by, one], ty);
                let value = self.b.value([Op::Div, Op::Rem][self.random.below(2) as usize], &[a, by], ty);
                self.keep(value, number);
            }
            8 => {
                let ops = [Op::Eq, Op::Ne, Op::Lt, Op::Le, Op::Gt, Op::Ge];
                let inputs = [self.any(number), self.any(number)];
                let value = self.b.value(ops[self.random.below(6) as usize], &inputs, boolean);
                self.keep(value, BOOL);
            }
            9 | 10 => {
                let ops = [Op::AddOverflow, Op::SubOverflow, Op::MulOverflow];
                let inputs = [self.any(number), self.any(number)];
                let node = self.b.node(ops[self.random.below(3) as usize], 0, &inputs, &[ty, boolean]);
                let outputs = [self.b.output(node, 0), self.b.output(node, 1)];
                self.keep(outputs[0], number);
                self.keep(outputs[1], BOOL);
            }
            11 if self.random.below(2) == 0 => {
                let value = self.any(uint(4));
                self.call("log", &[value]);
            }
            11 => {
                let arguments: Vec<Value> = (0..PARAMETERS).map(|_| self.any(uint(8))).collect();
                let value = self.call("mix", &arguments);
                self.keep(value, uint(8));
            }
            12..=14 => self.choice(depth - 1),
            _ => self.repetition(depth - 1),
        }
    }

    /// Does some steps, and forgets afterwards what they have made.
    fn inside(&mut self, depth: u32, wanted: &[Number]) -> Vec<Value> {
        let known = self.known.len();
        for _ in 0..self.random.below(6) {
            self.step(depth);
        }
        let results = wanted.iter().map(|number| self.any(*number)).collect();
        self.known.truncate(known);
        results
    }

    /// One of two numbers of ways.
    fn ways(&mut self, condition: Value, no: u64, yes: u64) -> Value {
        let way = self.b.way_type();
        let choice = self.b.begin_choice(condition, 2);
        for (at, number) in [no, yes].into_iter().enumerate() {
            self.b.go_to(choice.region(at));
            let number = self.b.constant(way, number);
            self.b.end_region(choice.region(at), &[number]);
        }
        let node = self.b.end_choice(choice);
        self.b.output(node, 0)
    }

    fn choice(&mut self, depth: u32) {
        // Sometimes one of three ways.
        let is_two = self.random.below(4) > 0;
        let selector = if is_two {
            self.any(BOOL)
        } else {
            let (a, b) = (self.any(BOOL), self.any(BOOL));
            let first = self.ways(a, 1, 2);
            let way = self.b.way_type();
            let choice = self.b.begin_choice(b, 2);
            self.b.go_to(choice.region(0));
            let zero = self.b.constant(way, 0);
            self.b.end_region(choice.region(0), &[zero]);
            self.b.end_region(choice.region(1), &[first]);
            let node = self.b.end_choice(choice);
            self.b.output(node, 0)
        };
        let wanted: Vec<Number> = (0..self.random.below(4)).map(|_| self.number()).chain([BOOL]).collect();
        let ways = if is_two { 2 } else { 3 };
        let choice = self.b.begin_choice(selector, ways);
        let before = self.state;
        for way in 0..ways {
            self.b.go_to(choice.region(way));
            self.state = before;
            let mut results = self.inside(depth, &wanted);
            results.push(self.state);
            self.b.end_region(choice.region(way), &results);
        }
        let node = self.b.end_choice(choice);
        self.state = self.b.output(node, wanted.len());
        self.b.outputs(node).zip(wanted).for_each(|(value, number)| self.keep(value, number));
    }

    fn repetition(&mut self, depth: u32) {
        let variables: Vec<Number> = (0..1 + self.random.below(3)).map(|_| self.number()).collect();
        let counter = type_of(&mut self.b, uint(2));
        let mut start: Vec<Value> = variables.iter().map(|number| self.any(*number)).collect();
        start.extend([self.b.constant(counter, 0), self.state]);
        let body = self.b.begin_loop(&start);
        let known = self.known.len();
        let own: Vec<Value> = body.args().collect();
        own.iter().zip(&variables).for_each(|(value, number)| self.keep(*value, *number));
        self.state = own[variables.len() + 1];
        let mut next = self.inside(depth, &variables);
        // Now and then two variables change places.
        if self.random.below(3) == 0 && variables.len() > 1 && variables[0] == variables[1] {
            (next[0], next[1]) = (own[1], own[0]);
        }
        let (one, rounds) = (self.b.constant(counter, 1), self.random.below(5));
        let count = self.b.value(Op::Add, &[own[variables.len()], one], counter);
        let rounds = self.b.constant(counter, rounds);
        let boolean = self.b.bool_type();
        let again = self.b.value(Op::Lt, &[count, rounds], boolean);
        next.extend([count, self.state]);
        self.known.truncate(known);
        let node = self.b.end_loop(body, again, &next, &[]);
        self.state = self.b.output(node, variables.len() + 1);
        self.b.outputs(node).zip(variables).for_each(|(value, number)| self.keep(value, number));
    }
}

fn function(random: &mut Random) -> (Graph, Vec<Number>) {
    let mut b = Builder::new();
    let types: Vec<Number> = (0..PARAMETERS).map(|_| WHOLE[random.below(8) as usize]).collect();
    let mut known = vec![];
    for number in &types {
        let ty = type_of(&mut b, *number);
        known.push((b.parameter(ty), *number));
    }
    let state = b.state_type();
    let state = b.parameter(state);
    let mut make = Make { b, random, known, state };
    for _ in 0..4 + make.random.below(20) {
        make.step(2);
    }
    // Everything that was made counts for the result.
    let ty = type_of(&mut make.b, uint(8));
    let mut sum = make.b.constant(ty, 0);
    for (value, _) in make.known.clone() {
        let wide = make.b.value(Op::Cast, &[value], ty);
        let turned = make.b.value(Op::Xor, &[sum, wide], ty);
        let factor = make.b.constant(ty, 0x0100_0000_01B3);
        sum = make.b.value(Op::Mul, &[turned, factor], ty);
    }
    let state = make.state;
    (make.b.finish(&[sum, state]).to_owned(), types)
}

#[test]
fn random_calculations_give_what_they_should() {
    let mut random = Random::default();
    let (mut graphs, mut runs, mut expected) = (vec![], vec![], vec![]);
    for at in 0..2_000 {
        let (graph, types) = function(&mut random);
        check(&graph.view()).unwrap_or_else(|e| panic!("{e}\n{}", graph.view()));
        for _ in 0..3 {
            let held: Vec<u64> = types.iter().map(|number| number.write(random.below(u64::MAX).into())).collect();
            let mut machine = Machine::new([("f", graph.view())], Log::default(), 1_000_000);
            let result = machine.call("f", &held).unwrap().expect("the result is defined");
            expected.push(Seen { logged: machine.world.0, end: End::Result(result) });
            runs.push((at, types.iter().zip(&held).map(|(number, bits)| handed_over(*number, *bits)).collect()));
        }
        graphs.push(graph);
    }
    for (set, registers) in register_sets() {
        let seen = run(&format!("expressions-{set}"), &graphs, &runs, &registers);
        for ((seen, expected), (function, arguments)) in seen.into_iter().zip(&expected).zip(&runs) {
            let graph = &graphs[*function];
            assert_eq!(seen, *expected, "registers: {set}, f{function} with {arguments:x?}\n{}", graph.view());
        }
    }
}
