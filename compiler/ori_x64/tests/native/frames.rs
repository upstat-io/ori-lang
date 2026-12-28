//! How much stack a function takes and how much code it becomes. Both go by how many variables it has and how much it
//! does, and not by how often its ways part and meet again.

use iced_x86::{Decoder, Instruction, Mnemonic, OpKind, Register};
use ori_eval::{Machine, World};
use ori_graph::{Exit, Flow, Graph, Op, Slot, Type, Value, check};
use ori_passes::{Sequence, USUAL};
use ori_x64::{Generator, Registers};

use crate::driver::{End, register_sets, run};
use crate::numbers::{type_of, uint};

/// A function of one number with some variables, which gives back a number that depends on all of them.
struct Program {
    flow: Flow,
    number: Type,
    parameter: Value,
    variables: Vec<Slot>,
}

impl Program {
    fn new(variables: u64) -> Program {
        let mut flow = Flow::new();
        let number = type_of(&mut flow.builder, uint(8));
        let state = flow.builder.state_type();
        let (parameter, state) = (flow.builder.parameter(number), flow.builder.parameter(state));
        flow.set(Flow::STATE, state);
        let mut program = Program { flow, number, parameter, variables: vec![] };
        for at in 0..variables {
            let slot = program.flow.slot();
            let bits = program.constant(at * 0x0101_0101);
            let value = program.compute(Op::Xor, parameter, bits);
            program.flow.set(slot, value);
            program.variables.push(slot);
        }
        program
    }

    fn constant(&mut self, number: u64) -> Value {
        self.flow.builder.constant(self.number, number)
    }

    fn compute(&mut self, op: Op, a: Value, b: Value) -> Value {
        self.flow.builder.value(op, &[a, b], self.number)
    }

    fn get(&self, at: u64) -> Value {
        self.flow.get(self.variables[at as usize % self.variables.len()]).expect("every variable has a value")
    }

    /// Turns some bits of a variable around, depending on another one.
    fn change(&mut self, at: u64) {
        let by = type_of(&mut self.flow.builder, uint(4));
        let by = self.flow.builder.constant(by, at % 5 + 1);
        let shifted = self.compute(Op::Shr, self.get(at * 7 + 3), by);
        let changed = self.compute(Op::Xor, self.get(at), shifted);
        self.flow.set(self.variables[at as usize % self.variables.len()], changed);
    }

    fn change_all(&mut self) {
        (0..self.variables.len() as u64).for_each(|at| self.change(at));
    }

    fn is_parameter(&mut self, number: u64) -> Value {
        let (boolean, number) = (self.flow.builder.bool_type(), self.constant(number));
        self.flow.builder.value(Op::Eq, &[self.parameter, number], boolean)
    }

    fn finish(mut self) -> Graph {
        let mut sum = self.constant(0);
        for at in 0..self.variables.len() as u64 {
            let factor = self.constant(0x0100_0000_01B3);
            sum = self.compute(Op::Mul, sum, factor);
            sum = self.compute(Op::Xor, sum, self.get(at));
        }
        self.flow.set(Flow::RESULT, sum);
        let graph = self.flow.finish(Ok(()), self.number);
        check(&graph).unwrap();
        Sequence::new(USUAL).unwrap().run(&graph).to_owned()
    }
}

/// So many `if` in a row, each of which changes all variables.
fn branches(variables: u64, count: u64) -> Graph {
    let mut program = Program::new(variables);
    for at in 0..count {
        let bit = program.constant(1 << (at % 64));
        let bit = program.compute(Op::And, program.parameter, bit);
        let (boolean, zero) = (program.flow.builder.bool_type(), program.constant(0));
        let is_set = program.flow.builder.value(Op::Ne, &[bit, zero], boolean);
        let fork = program.flow.fork(is_set, 2);
        program.flow.enter(&fork, 1);
        program.change_all();
        program.flow.leave(&fork, Ok(()));
        program.flow.enter(&fork, 0);
        program.flow.leave(&fork, Ok(()));
        program.flow.join(fork).unwrap();
    }
    program.finish()
}

/// So many `else if` in a row, each of which changes one variable.
fn alternatives(variables: u64, count: u64) -> Graph {
    let mut program = Program::new(variables);
    let mut forks = vec![];
    for at in 0..count {
        let test = program.is_parameter(at);
        let fork = program.flow.fork(test, 2);
        program.flow.enter(&fork, 1);
        program.change(at);
        program.flow.leave(&fork, Ok(()));
        program.flow.enter(&fork, 0);
        forks.push(fork);
    }
    for fork in forks.into_iter().rev() {
        program.flow.leave(&fork, Ok(()));
        program.flow.join(fork).unwrap();
    }
    program.finish()
}

/// A block with so many ways out, each of them after one more variable has changed.
fn ways_out(variables: u64, count: u64) -> Graph {
    let mut program = Program::new(variables);
    let block = program.flow.begin_block();
    for at in 0..count {
        let test = program.is_parameter(at);
        let fork = program.flow.fork(test, 2);
        program.flow.enter(&fork, 1);
        let left = program.flow.jump(Exit::Out(block.target()));
        program.flow.leave(&fork, Err(left));
        program.flow.enter(&fork, 0);
        program.flow.leave(&fork, Ok(()));
        program.flow.join(fork).unwrap();
        program.change(at);
    }
    program.flow.end_block(block, Ok(())).unwrap();
    program.finish()
}

/// A loop that changes all variables so many times in each of three rounds.
fn rounds(variables: u64, count: u64) -> Graph {
    let mut program = Program::new(variables);
    let counter = program.flow.slot();
    let zero = program.constant(0);
    program.flow.set(counter, zero);
    let changing = [&program.variables[..], &[counter]].concat();
    let round = program.flow.begin_loop(&changing);
    (0..count).for_each(|_| program.change_all());
    let (one, three, boolean) = (program.constant(1), program.constant(3), program.flow.builder.bool_type());
    let next = program.compute(Op::Add, program.flow.get(counter).unwrap(), one);
    program.flow.set(counter, next);
    let is_last = program.flow.builder.value(Op::Eq, &[next, three], boolean);
    let fork = program.flow.fork(is_last, 2);
    program.flow.enter(&fork, 1);
    let left = program.flow.jump(Exit::Out(round.target()));
    program.flow.leave(&fork, Err(left));
    program.flow.enter(&fork, 0);
    program.flow.leave(&fork, Ok(()));
    let goes_on = program.flow.join(fork);
    program.flow.end_loop(round, goes_on).unwrap();
    program.finish()
}

/// Values that change places from round to round: pairs, circles of three, and a long one.
fn circles(variables: u64) -> Graph {
    let mut program = Program::new(variables);
    let counter = program.flow.slot();
    let zero = program.constant(0);
    program.flow.set(counter, zero);
    let changing = [&program.variables[..], &[counter]].concat();
    let round = program.flow.begin_loop(&changing);
    let before: Vec<Value> = (0..variables).map(|at| program.get(at)).collect();
    let next = |at: usize| match at {
        0..6 => at ^ 1,
        6..12 => 6 + (at / 3 * 3 + (at + 1) % 3 - 6),
        _ if at + 1 == before.len() => 12,
        _ => at + 1,
    };
    for at in 0..before.len() {
        program.flow.set(program.variables[at], before[next(at)]);
    }
    let (one, seven, boolean) = (program.constant(1), program.constant(7), program.flow.builder.bool_type());
    let counted = program.compute(Op::Add, program.flow.get(counter).unwrap(), one);
    program.flow.set(counter, counted);
    let is_last = program.flow.builder.value(Op::Eq, &[counted, seven], boolean);
    let fork = program.flow.fork(is_last, 2);
    program.flow.enter(&fork, 1);
    let left = program.flow.jump(Exit::Out(round.target()));
    program.flow.leave(&fork, Err(left));
    program.flow.enter(&fork, 0);
    program.flow.leave(&fork, Ok(()));
    let goes_on = program.flow.join(fork);
    program.flow.end_loop(round, goes_on).unwrap();
    program.finish()
}

/// What a function takes: the bytes of its code, and those of its frame.
#[derive(Clone, Copy, Debug)]
struct Taken {
    code: usize,
    stack: u64,
}

fn taken(graph: &Graph, registers: &Registers) -> Taken {
    let mut generator = Generator::new(*registers);
    let code = generator.compile(&graph.view()).bytes;
    let is_down = |i: &Instruction| i.mnemonic() == Mnemonic::Sub && i.op0_register() == Register::RSP;
    let is_begin = |i: &Instruction| {
        i.mnemonic() == Mnemonic::Push || is_down(i) || i.mnemonic() == Mnemonic::Or && i.memory_base() == Register::RSP
    };
    let begin = Decoder::new(64, code, 0).into_iter().take_while(is_begin);
    let stack = begin.map(|i| match i.mnemonic() {
        Mnemonic::Push => 8,
        Mnemonic::Sub if i.op1_kind() != OpKind::Register => i.immediate(1),
        _ => 0,
    });
    Taken { code: code.len(), stack: stack.sum() }
}

/// Nothing outside of a function takes part here.
struct Nobody;

impl World for Nobody {
    fn call(&mut self, _: &str, _: &[u64]) -> Option<u64> {
        None
    }
}

/// Runs a function with each register set, and compares it with what the graph says.
fn assert_does(name: &str, graph: Graph) {
    let numbers = [0, 1, 2, 5, 38, 39, 40, 41, 0x5555_5555_5555_5555, 0xAAAA_AAAA_AAAA_AAAA, u64::MAX];
    let runs = numbers.map(|number| (0, vec![number]));
    let expected = numbers.map(|number| {
        let mut machine = Machine::new([("f", graph.view())], Nobody, 1_000_000);
        End::Result(machine.call("f", &[number]).unwrap().expect("the result is defined"))
    });
    let graphs = [graph];
    for (set, registers) in register_sets() {
        let seen = run(&format!("{name}-{set}"), &graphs, &runs, &registers);
        assert_eq!(seen.into_iter().map(|seen| seen.end).collect::<Vec<_>>(), expected, "registers: {set}");
    }
}

#[test]
fn a_longer_function_needs_no_more_stack() {
    const VARIABLES: u64 = 12;
    // What is not a variable is only needed for a moment, and there is little of that at the same time.
    const MOST: u64 = 8 * (VARIABLES + 12);
    for (name, make) in [
        ("branches", branches as fn(u64, u64) -> Graph),
        ("alternatives", alternatives),
        ("ways-out", ways_out),
        ("rounds", rounds),
    ] {
        for (set, registers) in register_sets() {
            let [short, long] = [40, 400].map(|count| taken(&make(VARIABLES, count), &registers).stack);
            assert!(long <= MOST && long <= short + 16, "{name}, registers: {set}: {short} bytes, then {long}");
        }
        assert_does(&format!("stack-{name}"), make(VARIABLES, 40));
    }
}

#[test]
fn code_and_stack_grow_evenly_with_variables_and_ways() {
    for (name, make, per_way) in
        [("alternatives", alternatives as fn(u64, u64) -> Graph, 150), ("ways-out", ways_out, 200)]
    {
        for (set, registers) in register_sets() {
            for count in [100, 400] {
                let Taken { code, stack } = taken(&make(count, count), &registers);
                assert!(stack <= 8 * (count + 12), "{name}, registers: {set}: {stack} bytes of stack for {count}");
                assert!(code as u64 <= per_way * count, "{name}, registers: {set}: {code} bytes of code for {count}");
            }
        }
        assert_does(&format!("ways-{name}"), make(60, 60));
    }
}

/// Nothing is moved from one place to another at the end of a round.
#[test]
fn each_variable_of_a_loop_stays_in_one_place() {
    const VARIABLES: u64 = 40;
    let graph = rounds(VARIABLES, 1);
    for (set, registers) in register_sets() {
        let mut generator = Generator::new(registers);
        let code = generator.compile(&graph.view()).bytes;
        let all: Vec<Instruction> = Decoder::new(64, code, 0).into_iter().collect();
        let is_back = |i: &&Instruction| i.op0_kind() == OpKind::NearBranch64 && i.near_branch64() < i.ip();
        let back = all.iter().find(is_back).expect("the loop jumps back to its beginning");
        let round = all.iter().filter(|i| (back.near_branch64()..back.ip()).contains(&i.ip())).count() as u64;
        // To load the other variable, to shift it, and to change this one. Then the counter, the test and the jump.
        assert!(round <= 3 * VARIABLES + 6, "registers: {set}: {round} instructions in a round");
    }
    assert_does("places", graph);
}

#[test]
fn values_that_change_places_do_so_all_at_once() {
    for variables in [12, 13, 14, 40] {
        assert_does(&format!("circles-{variables}"), circles(variables));
    }
}
