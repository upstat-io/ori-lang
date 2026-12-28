//! A program does the same after a pass as before it, and the same as when it is run step by step.

use ori_eval::{Machine, Trouble, World};
use ori_graph::{EventKind, GraphRef, Op, Value, check};
use ori_passes::{PASSES, Sequence};
use ori_samples::{Outcome, Program, Random, VARIABLES, to_graph, walk};

/// Writes down what the program does. Leaving the program is an unknown function here, which ends the run.
#[derive(Default)]
struct Log(Vec<u8>);

impl World for Log {
    fn call(&mut self, symbol: &str, arguments: &[u64]) -> Option<u64> {
        (symbol == "log").then(|| {
            self.0.push(arguments[0] as u8);
            0
        })
    }
}

fn run(graph: &GraphRef, held: &[u8]) -> (Outcome, Vec<u8>) {
    let arguments: Vec<u64> = held.iter().map(|b| (*b).into()).collect();
    let mut machine = Machine::new([("f", *graph)], Log::default(), 20_000);
    let outcome = match machine.call("f", &arguments) {
        Ok(Some(result)) => Outcome::Result(result as u8),
        Err(Trouble::Unknown(symbol)) if symbol == "exit" => Outcome::Exit,
        Err(Trouble::Steps) => Outcome::Endless,
        other => panic!("it ends with {other:?}\n{graph}"),
    };
    (outcome, machine.world.0)
}

fn assert_same(graph: &GraphRef, program: &Program, held: [u8; VARIABLES], what: &str) {
    let (expected, expected_log) = walk(program, held, 300);
    check(graph).unwrap_or_else(|e| panic!("{what}: {e}\n{program:#?}\n{graph}"));
    let (got, log) = run(graph, &held);
    assert_eq!(got, expected, "{what}\n{program:#?}\n{graph}");
    // Steps are counted differently here and there, so of a run that never ends one may have seen more than the other.
    let seen =
        if got == Outcome::Endless { log.len().min(expected_log.len()) } else { log.len().max(expected_log.len()) };
    assert_eq!(log.get(..seen), expected_log.get(..seen), "{what}\n{program:#?}\n{graph}");
}

#[test]
fn every_pass_keeps_what_a_program_does() {
    let mut random = Random::default();
    let mut ends = [0; 3];
    // Each of them sees all the programs, one after another.
    let mut passes: Vec<(&str, Sequence)> =
        PASSES.iter().map(|pass| (pass.name, Sequence::new(&[pass.name]).unwrap())).collect();
    for _ in 0..3_000 {
        let program = random.program(VARIABLES);
        let held = random.bytes();
        ends[match walk(&program, held, 300).0 {
            Outcome::Result(_) => 0,
            Outcome::Exit => 1,
            Outcome::Endless => 2,
        }] += 1;
        let graph = to_graph(&program);
        assert_same(&graph.view(), &program, held, "as built");
        for (name, pass) in &mut passes {
            assert_same(&pass.run(&graph.view()), &program, held, name);
        }
    }
    assert!(ends[0] > 1_500 && ends[1] > 15 && ends[2] > 50, "the programs are too much alike: {ends:?}");
}

/// Whether everything in a graph has an effect on what the function gives. It goes from use to use until nothing new is
/// found, over and over again, which is slow and plain.
fn is_all_needed(g: &GraphRef) -> bool {
    let mut needed = vec![false; g.value_type.len()];
    g.results(GraphRef::ROOT).iter().for_each(|value| needed[value.index()] = true);
    g.args(GraphRef::ROOT).skip(g.context.len()).for_each(|value| needed[value.index()] = true);
    loop {
        let before = needed.clone();
        for node in g.nodes() {
            let outputs: Vec<bool> = g.outputs(node).map(|output| needed[output.index()]).collect();
            let mut needs = |value: &Value| needed[value.index()] = true;
            match g.op(node) {
                Op::Gamma if outputs.contains(&true) => {
                    needs(&g.inputs(node)[0]);
                    for region in g.regions_of(node) {
                        g.results(region)
                            .iter()
                            .zip(&outputs)
                            .filter(|(_, needed)| **needed)
                            .for_each(|(v, _)| needs(v));
                    }
                }
                Op::Theta => {
                    let body = g.body(node);
                    for (at, argument) in g.args(body).enumerate() {
                        if outputs[at] || needed[argument.index()] {
                            let together = [g.results(body)[0], g.results(body)[at + 1], g.inputs(node)[at], argument];
                            together.iter().for_each(|value| needed[value.index()] = true);
                            needed[g.output(node, at).index()] = true;
                        }
                    }
                }
                Op::Gamma => {}
                _ if outputs.contains(&true) => {
                    g.inputs(node).iter().for_each(&mut needs);
                    g.outputs(node).for_each(|output| needs(&output));
                }
                _ => {}
            }
        }
        if needed == before {
            return !needed.contains(&false) && g.nodes().all(|node| g.outputs(node).len() > 0);
        }
    }
}

/// Whether two graphs lie at the same place.
fn is_same(a: &GraphRef, b: &GraphRef) -> bool {
    std::ptr::eq(a.node_op, b.node_op) && std::ptr::eq(a.input, b.input) && std::ptr::eq(a.event_value, b.event_value)
}

/// What happens to the variables outside of all choices and loops.
fn happens_outside(g: &GraphRef) -> Vec<(EventKind, u32)> {
    let stretches = (0..).zip(g.stretch_region).filter(|(_, region)| **region == GraphRef::ROOT);
    let events = stretches.flat_map(|(stretch, _)| g.events_in(stretch)).map(|at| g.event(at));
    events.map(|event| (event.kind, event.local)).collect()
}

#[test]
fn pruning_takes_away_what_is_not_needed_and_writes_nothing_else() {
    let mut random = Random::default();
    let (mut once, mut twice) = (Sequence::new(&["prune"]).unwrap(), Sequence::new(&["prune"]).unwrap());
    let (mut removed, mut untouched) = (0, 0);
    for _ in 0..500 {
        let graph = to_graph(&random.program(VARIABLES));
        let graph = graph.view();
        let once = once.run(&graph);
        removed += graph.node_op.len() - once.node_op.len();
        untouched += usize::from(is_same(&once, &graph));
        assert!(is_all_needed(&once), "something is left that nobody needs:\n{once}");
        assert!(is_same(&once, &graph) || once.value_type.len() < graph.value_type.len(), "{graph}\n{once}");
        assert!(is_same(&twice.run(&once), &once), "a second time there is nothing left to do:\n{once}");
        // Types, places, variables and texts lie where they lay before.
        assert!(std::ptr::eq(once.type_kind, graph.type_kind) && std::ptr::eq(once.span_file, graph.span_file));
        assert!(std::ptr::eq(once.local_name, graph.local_name) && std::ptr::eq(once.text, graph.text));
        // Whatever happens to a variable in a region that is still there is still known.
        assert_eq!(happens_outside(&once), happens_outside(&graph));
        let is_whole = once.stretch_region.len() == graph.stretch_region.len();
        let ways = if is_whole { graph.ways().collect() } else { vec![] };
        assert_eq!(once.ways().collect::<Vec<_>>(), ways, "the ways are only known between all stretches of the code");
    }
    assert!(removed > 500, "only {removed} nodes were removed");
    assert!(untouched > 10, "only {untouched} graphs are as they were");
}

#[test]
fn an_unknown_pass_is_refused() {
    let error = Sequence::new(&["prune", "fold"]).err().unwrap();
    let expected = "there is no pass `fold`, only `prune`, which removes everything that no result depends on";
    assert_eq!(error.to_string(), expected);
}
