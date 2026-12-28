//! What functions do at their edges: how they end, what they get back from calls, and how much stack they take.

use std::cmp::Ordering;

use ori_graph::{Builder, Graph, Number, Op, Type, TypeKind, Value, check};
use ori_x64::Generator;

use crate::driver::{End, ILLEGAL, Seen, register_sets, run};
use crate::numbers::{BOOL, WHOLE, int, type_of, uint};

struct Function {
    b: Builder,
    parameters: Vec<Value>,
    state: Value,
}

impl Function {
    /// A function whose parameters are as many `u64`.
    fn new(parameters: usize) -> Function {
        Function::with(&vec![uint(8); parameters])
    }

    fn with(parameters: &[Number]) -> Function {
        let mut b = Builder::new();
        let types: Vec<Type> = parameters.iter().map(|number| type_of(&mut b, *number)).collect();
        let parameters = types.into_iter().map(|ty| b.parameter(ty)).collect();
        let state = b.state_type();
        let state = b.parameter(state);
        Function { b, parameters, state }
    }

    fn call(&mut self, symbol: &str, arguments: &[Value], kind: TypeKind, size: u32) -> Value {
        let result = self.b.ty(kind, size, "", &[]);
        let parts: Vec<_> = arguments.iter().map(|a| self.b.type_of(*a)).chain([result]).collect();
        let ty = self.b.ty(TypeKind::Function, 0, symbol, &parts);
        let function = self.b.context(symbol, ty);
        let state = self.b.state_type();
        let node = self.b.node(Op::Call, 0, &[&[function], arguments, &[self.state]].concat(), &[result, state]);
        self.state = self.b.output(node, 1);
        self.b.output(node, 0)
    }

    fn number(&mut self, number: u64) -> Value {
        let ty = type_of(&mut self.b, uint(8));
        self.b.constant(ty, number)
    }

    fn compute(&mut self, op: Op, a: Value, b: Value) -> Value {
        let ty = self.b.type_of(a);
        self.b.value(op, &[a, b], ty)
    }

    /// One of two numbers, the second one if a condition holds.
    fn choice(&mut self, condition: Value, numbers: [(Type, u64); 2]) -> Value {
        let choice = self.b.begin_choice(condition, 2);
        for (way, (ty, number)) in numbers.into_iter().enumerate() {
            self.b.go_to(choice.region(way));
            let number = self.b.constant(ty, number);
            self.b.end_region(choice.region(way), &[number]);
        }
        let node = self.b.end_choice(choice);
        self.b.output(node, 0)
    }

    fn finish(mut self, result: Value) -> Graph {
        let graph = self.b.finish(&[result, self.state]);
        check(&graph).unwrap();
        graph.to_owned()
    }
}

/// Runs one function with each register set, and compares what it did.
fn assert_does(name: &str, graph: Graph, runs: &[(&[u64], &[u32], End)]) {
    let graphs = [graph];
    let calls: Vec<(usize, Vec<u64>)> = runs.iter().map(|(arguments, ..)| (0, arguments.to_vec())).collect();
    for (set, registers) in register_sets() {
        let seen = run(&format!("{name}-{set}"), &graphs, &calls, &registers);
        for (seen, (arguments, logged, end)) in seen.into_iter().zip(runs) {
            assert_eq!(seen, Seen { logged: logged.to_vec(), end: *end }, "registers: {set}, with {arguments:x?}");
        }
    }
}

/// Goes one of two ways. The way for "yes" does something and then ends the program.
fn ends_if_large(end: impl FnOnce(&mut Function)) -> Graph {
    let mut f = Function::new(2);
    let (a, b) = (f.parameters[0], f.parameters[1]);
    let bound = f.number(100);
    let boolean = f.b.bool_type();
    let is_large = f.b.value(Op::Gt, &[a, bound], boolean);
    let choice = f.b.begin_choice(is_large, 2);
    let before = f.state;
    f.b.go_to(choice.region(1));
    f.call("log", &[a], TypeKind::Tuple, 0);
    end(&mut f);
    let nothing = f.b.value(Op::Undef, &[], f.b.type_of(a));
    f.b.end_region(choice.region(1), &[nothing, f.state]);
    f.b.go_to(choice.region(0));
    let sum = f.compute(Op::Add, a, b);
    f.b.end_region(choice.region(0), &[sum, before]);
    let node = f.b.end_choice(choice);
    f.state = f.b.output(node, 1);
    let result = f.compute(Op::Mul, f.b.output(node, 0), b);
    f.finish(result)
}

#[test]
fn an_abort_ends_the_program() {
    let graph = ends_if_large(|f| {
        let state = f.b.state_type();
        let node = f.b.node(Op::Abort, 0, &[f.state], &[state]);
        f.state = f.b.output(node, 0);
    });
    let runs: [(&[u64], &[u32], End); 2] =
        [(&[100, 3], &[], End::Result(309)), (&[101, 3], &[101], End::Signal(ILLEGAL))];
    assert_does("abort", graph, &runs);
}

#[test]
fn a_call_that_never_returns_ends_the_program() {
    let graph = ends_if_large(|f| {
        let status = f.number(7);
        f.call("exit", &[status], TypeKind::Never, 0);
    });
    assert_does("never", graph, &[(&[1, 3], &[], End::Result(12)), (&[500, 3], &[500], End::Exit)]);
}

#[test]
fn code_behind_a_call_that_should_never_return_is_never_reached() {
    // A function that breaks its word and returns.
    let graph = ends_if_large(|f| {
        f.call("dirty", &[f.parameters[1]], TypeKind::Never, 0);
    });
    assert_does("returns", graph, &[(&[500, 3], &[500], End::Signal(ILLEGAL))]);
}

#[test]
fn a_loop_can_depend_on_an_answer_from_before_it() {
    // Whether the first sum overflows decides about another round. That the sum in the loop overflows does not.
    let mut f = Function::new(2);
    let (a, b) = (f.parameters[0], f.parameters[1]);
    let (number, boolean) = (f.b.type_of(a), f.b.bool_type());
    let node = f.b.node(Op::AddOverflow, 0, &[a, b], &[number, boolean]);
    let (sum, overflows) = (f.b.output(node, 0), f.b.output(node, 1));
    let body = f.b.begin_loop(&[sum]);
    let doubled = f.compute(Op::Add, body.arg(0), body.arg(0));
    let node = f.b.end_loop(body, overflows, &[doubled], &[]);
    let result = f.b.output(node, 0);
    let graph = f.finish(result);
    assert_does("before", graph, &[(&[1 << 63, 1], &[], End::Result(2)), (&[3, 4], &[], End::Result(14))]);
}

#[test]
fn a_loop_can_depend_on_what_a_choice_right_before_its_end_gives() {
    // It doubles a number up to 100. What each way gives as a second number says whether that was the last round.
    let mut f = Function::new(2);
    let (a, b) = (f.parameters[0], f.parameters[1]);
    let boolean = f.b.bool_type();
    let body = f.b.begin_loop(&[a]);
    let (held, bound) = (body.arg(0), f.number(100));
    let is_large = f.b.value(Op::Gt, &[held, bound], boolean);
    let choice = f.b.begin_choice(is_large, 2);
    f.b.go_to(choice.region(0));
    let doubled = f.compute(Op::Add, held, held);
    f.b.end_region(choice.region(0), &[doubled, b]);
    f.b.end_region(choice.region(1), &[held, held]);
    let node = f.b.end_choice(choice);
    let again = f.b.value(Op::Eq, &[f.b.output(node, 1), b], boolean);
    let next = f.b.output(node, 0);
    let node = f.b.end_loop(body, again, &[next], &[]);
    let result = f.b.output(node, 0);
    let graph = f.finish(result);
    assert_does("way", graph, &[(&[3, 1], &[], End::Result(192)), (&[200, 1], &[], End::Result(200))]);
}

#[test]
fn an_answer_that_a_way_settles_is_the_right_one() {
    // The first choice gives one of two numbers, and the second one asks how that compares with a third.
    const NUMBERS: [u64; 5] = [0, 1, 1 << 63, u64::MAX - 1, u64::MAX];
    let (mut graphs, mut runs, mut expected) = (vec![], vec![], vec![]);
    for kind in [TypeKind::Int, TypeKind::Uint] {
        let order = |a: u64, b: u64| if kind.is_signed() { (a as i64).cmp(&(b as i64)) } else { a.cmp(&b) };
        type Answer = fn(Ordering) -> bool;
        let questions: [(Op, Answer); 6] = [
            (Op::Eq, Ordering::is_eq),
            (Op::Ne, Ordering::is_ne),
            (Op::Lt, Ordering::is_lt),
            (Op::Le, Ordering::is_le),
            (Op::Gt, Ordering::is_gt),
            (Op::Ge, Ordering::is_ge),
        ];
        for ((op, answer), third) in questions.into_iter().flat_map(|q| NUMBERS.map(|number| (q, number))) {
            for at in 0..NUMBERS.len() {
                let given = [NUMBERS[at], NUMBERS[(at + 1) % NUMBERS.len()]];
                let mut f = Function::new(1);
                let (ty, boolean) = (f.b.ty(kind, 8, "", &[]), f.b.bool_type());
                let bound = f.number(100);
                let is_large = f.b.value(Op::Gt, &[f.parameters[0], bound], boolean);
                let number = f.choice(is_large, given.map(|number| (ty, number)));
                let third_number = f.b.constant(ty, third);
                let holds = f.b.value(op, &[number, third_number], boolean);
                let unsigned = f.b.type_of(f.parameters[0]);
                let result = f.choice(holds, [(unsigned, 10), (unsigned, 20)]);
                for (parameter, given) in [(1, given[0]), (101, given[1])] {
                    runs.push((graphs.len(), vec![parameter]));
                    expected.push([10, 20][usize::from(answer(order(given, third)))]);
                }
                graphs.push(f.finish(result));
            }
        }
    }
    for (set, registers) in register_sets() {
        let seen = run(&format!("settled-{set}"), &graphs, &runs, &registers);
        for ((seen, expected), (graph, _)) in seen.into_iter().zip(&expected).zip(&runs) {
            assert_eq!(seen.end, End::Result(*expected), "registers: {set}\n{}", graphs[*graph].view());
        }
    }
}

#[test]
fn small_results_of_calls_are_not_trusted_beyond_their_size() {
    for (kind, size, expected) in
        [(TypeKind::Uint, 1, 0x80), (TypeKind::Uint, 2, 0x4280), (TypeKind::Int, 1, -0x80), (TypeKind::Int, 2, 0x4280)]
    {
        let mut f = Function::new(1);
        let narrow = f.call("dirty", &[f.parameters[0]], kind, size);
        let ty = f.b.ty(TypeKind::Int, 8, "", &[]);
        let wide = f.b.value(Op::Cast, &[narrow], ty);
        let graph = f.finish(wide);
        let end = End::Result(i64::from(expected) as u64);
        assert_does(&format!("dirty-{kind:?}-{size}"), graph, &[(&[0x4280], &[], end)]);
    }
}

#[test]
fn small_arguments_on_the_stack_are_not_trusted_beyond_their_size() {
    for number in WHOLE.into_iter().chain([BOOL]) {
        // The first six come in registers.
        let mut f = Function::with(&[vec![uint(8); 6], vec![number; 2]].concat());
        let wide = type_of(&mut f.b, int(8));
        let [seventh, eighth] = [6, 7].map(|at| f.b.value(Op::Cast, &[f.parameters[at]], wide));
        let difference = f.compute(Op::Sub, seventh, eighth);
        let graph = f.finish(difference);

        let used = u64::MAX >> (64 - 8 * number.size);
        let numbers = if number == BOOL { [0, 1] } else { [used / 2 + 1, used / 3] };
        let on_stack = numbers.map(|bits| 0xABCD_EF01_2345_6789 & !used | bits);
        let expected = number.read(numbers[0]) - number.read(numbers[1]);
        let name = format!("stack-{:?}-{}", number.kind, number.size);
        assert_does(&name, graph, &[(&[&[1; 6][..], &on_stack].concat(), &[], End::Result(expected as u64))]);
    }
}

#[test]
fn a_bool_in_a_register_is_not_trusted_beyond_its_byte() {
    const NO: u64 = 0xABCD_EF01_2345_6700;
    const YES: u64 = NO | 1;
    let runs = |[no, yes]: [u64; 2]| [(NO, no), (YES, yes)].map(|(given, result)| ([given, NO], End::Result(result)));
    let assert_gives = |name: &str, graph: Graph, results: [u64; 2]| {
        let runs = runs(results);
        assert_does(name, graph, &runs.each_ref().map(|(arguments, end)| (&arguments[..], &[][..], *end)));
    };

    let mut f = Function::with(&[BOOL; 2]);
    let ty = type_of(&mut f.b, int(8));
    let [one, other] = [0, 1].map(|at| f.b.value(Op::Cast, &[f.parameters[at]], ty));
    let sum = f.compute(Op::Add, one, other);
    assert_gives("bool-as-a-number", f.finish(sum), [0, 1]);

    let mut f = Function::with(&[BOOL; 2]);
    let ty = type_of(&mut f.b, uint(8));
    let one = f.choice(f.parameters[0], [(ty, 10), (ty, 20)]);
    let other = f.choice(f.parameters[1], [(ty, 1), (ty, 2)]);
    let sum = f.compute(Op::Add, one, other);
    assert_gives("bool-that-decides", f.finish(sum), [11, 21]);

    let mut f = Function::with(&[BOOL; 2]);
    let ty = type_of(&mut f.b, uint(8));
    let are_equal = f.compute(Op::Eq, f.parameters[0], f.parameters[1]);
    let result = f.choice(are_equal, [(ty, 3), (ty, 4)]);
    assert_gives("bools-that-are-compared", f.finish(result), [4, 3]);
}

#[test]
fn hundreds_of_values_at_once() {
    const COUNT: u64 = 1_500;
    let mut f = Function::new(1);
    let mut made = vec![];
    for at in 0..COUNT {
        let number = f.number(at * at);
        made.push(f.compute(Op::Xor, f.parameters[0], number));
    }
    f.call("log", &[f.parameters[0]], TypeKind::Tuple, 0);
    // In the opposite order, so that all of them are needed until here.
    let mut sum = f.number(0);
    for value in made.into_iter().rev() {
        let seven = f.number(7);
        sum = f.compute(Op::Mul, sum, seven);
        sum = f.compute(Op::Add, sum, value);
    }
    let graph = f.finish(sum);
    let expected =
        |held: u64| (0..COUNT).rev().fold(0u64, |sum, at| sum.wrapping_mul(7).wrapping_add(held ^ (at * at)));
    let runs: [(&[u64], &[u32], End); 2] =
        [(&[5], &[5], End::Result(expected(5))), (&[1 << 40], &[0], End::Result(expected(1 << 40)))];
    assert_does("many", graph.clone(), &runs);

    // No step down the stack may be larger than what the page below it catches.
    let mut generator = Generator::default();
    let decoder = iced_x86::Decoder::new(64, generator.compile(&graph.view()).bytes, 0);
    let instructions: Vec<iced_x86::Instruction> = decoder.into_iter().collect();
    let mut untouched = 0;
    let mut steps = 0;
    for instruction in instructions.iter().take_while(|i| i.mnemonic() != iced_x86::Mnemonic::Xor) {
        let is_stack = instruction.op0_register() == iced_x86::Register::RSP;
        match instruction.mnemonic() {
            iced_x86::Mnemonic::Sub if is_stack => {
                untouched += instruction.immediate(1);
                steps += 1;
            }
            iced_x86::Mnemonic::Or if instruction.memory_base() == iced_x86::Register::RSP => untouched = 0,
            _ => {}
        }
        assert!(untouched <= 4096, "a step of {untouched} bytes");
    }
    assert!(steps > 2 && untouched < 4096, "{steps} steps, the last of {untouched} bytes");
}
