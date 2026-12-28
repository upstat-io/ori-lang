//! However deeply regions lie inside each other, no step needs more stack for it.

use ori_graph::{Exit, Flow, Graph, Op, check};
use ori_passes::{Sequence, USUAL};

use crate::driver::{End, register_sets, run};
use crate::numbers::{type_of, uint};

const RETURNS: u64 = 50_000;

/// Compares its first parameter with one number after another, and returns early where it finds it. Everything that
/// follows such a test lies inside of a choice.
fn returns() -> Graph {
    let mut flow = Flow::new();
    let number = type_of(&mut flow.builder, uint(8));
    let (boolean, state) = (flow.builder.bool_type(), flow.builder.state_type());
    let (x, y) = (flow.builder.parameter(number), flow.builder.parameter(number));
    let state = flow.builder.parameter(state);
    flow.set(Flow::STATE, state);
    for at in 0..RETURNS {
        let bound = flow.builder.constant(number, at);
        let test = flow.builder.value(Op::Eq, &[x, bound], boolean);
        let fork = flow.fork(test, 2);
        flow.enter(&fork, 1);
        let sum = flow.builder.value(Op::Add, &[y, bound], number);
        flow.set(Flow::RESULT, sum);
        let left = flow.jump(Exit::Out(Flow::FUNCTION));
        flow.leave(&fork, Err(left));
        flow.enter(&fork, 0);
        flow.leave(&fork, Ok(()));
        flow.join(fork).unwrap();
    }
    flow.set(Flow::RESULT, y);
    let graph = flow.finish(Ok(()), number);
    check(&graph).unwrap();
    Sequence::new(USUAL).unwrap().run(&graph).to_owned()
}

#[test]
fn many_early_returns_in_a_row_need_no_more_stack_than_one() {
    // A level of recursion takes at least a hundred bytes, and this is less than ten for each of the returns.
    let small = std::thread::Builder::new().stack_size(400 * 1024);
    let compiled = small.spawn(|| {
        let graphs = [returns()];
        let runs = [0, 1, RETURNS / 2, RETURNS - 1, RETURNS, u64::MAX].map(|x| (0, vec![x, 7]));
        let seen =
            register_sets().into_iter().map(|(set, registers)| run(&format!("deep-{set}"), &graphs, &runs, &registers));
        seen.map(|seen| seen.into_iter().map(|seen| seen.end).collect()).collect::<Vec<Vec<End>>>()
    });
    let expected = [7, 8, 7 + RETURNS / 2, 6 + RETURNS, 7, 7].map(End::Result);
    for seen in compiled.unwrap().join().expect("no step runs out of stack") {
        assert_eq!(seen, expected);
    }
}
