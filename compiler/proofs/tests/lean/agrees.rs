//! The definitions in Lean do what the Rust code does. If they did not, proofs about them would say nothing about it.

use std::collections::BTreeMap;

use fastrand::Rng;
use ori_eval::compute;
use ori_graph::{Graph, GraphRef, Number, Op, Order, TypeKind, Value, check};
use ori_passes::Sequence;
use ori_samples::VARIABLES;

use crate::cases::{bits_like, corners, numbers_near, types};
use crate::lean::answers;
use crate::programs::Program;
use crate::tree::{Function, type_words};

/// What is asked, and what the Rust code gives.
struct Case {
    asks: String,
    gives: String,
}

fn case(asks: String, gives: impl ToString) -> Case {
    Case { asks, gives: gives.to_string() }
}

/// Asks the definitions, and tells where they give something else.
fn differences(cases: &[Case]) -> Vec<String> {
    let asks: Vec<String> = cases.iter().map(|case| case.asks.clone()).collect();
    let differ = cases.iter().zip(answers(&asks)).filter(|(case, answer)| case.gives != *answer);
    differ.map(|(case, answer)| format!("{}\n  Rust: {}\n  Lean: {answer}", case.asks, case.gives)).collect()
}

fn assert_same(cases: &[Case]) {
    let differ = differences(cases);
    let first = differ.iter().take(5).cloned().collect::<Vec<_>>().join("\n");
    assert!(differ.is_empty(), "{} of {} cases differ:\n{first}", differ.len(), cases.len());
}

/// Every number as it is read, and every number as it is written, of all types.
fn numbers(read: fn(Number, u64) -> i128, write: fn(Number, i128) -> u64) -> Vec<Case> {
    let mut random = Rng::with_seed(1);
    let mut cases = vec![];
    for of in types() {
        let words = type_words(of);
        let known = format!("{} {} {}", of.kind.is_signed(), of.bits(), of.smallest());
        cases.push(case(format!("type {words}"), known));
        for number in numbers_near(&mut random, of) {
            cases.push(case(format!("write {words} {number}"), write(of, number)));
            cases.push(case(format!("read {words} {}", number as u64), read(of, number as u64)));
        }
    }
    cases
}

/// @contract number.kind tests
/// @contract number.type tests
/// @contract number.is_signed tests
/// @contract number.bits tests
/// @contract number.read tests
/// @contract number.write tests
/// @contract number.smallest tests
#[test]
fn numbers_are_read_and_written_the_same() {
    let cases = numbers(Number::read, Number::write);
    assert!(cases.len() > 3_000);
    assert_same(&cases);
}

type Compute = fn(Op, Number, Number, &[u64]) -> Option<[u64; 2]>;

fn operations(random: &mut Rng, ops: &[Op], compute: Compute) -> Vec<Case> {
    let types: Vec<Number> = types().collect();
    let boolean = Number { kind: TypeKind::Bool, size: 1 };
    let mut cases = vec![];
    for op in ops {
        for of in &types {
            let pairs = corners(*of).into_iter().flat_map(|a| corners(*of).map(|b| (a, b)));
            let others: Vec<(u64, u64)> = (0..5).map(|_| (bits_like(random, *of), bits_like(random, *of))).collect();
            for (a, b) in pairs.chain(others) {
                let result = [*of, *of, boolean, types[random.usize(..types.len())]][random.usize(..4)];
                let asks = format!("compute {} {} {} {a} {b}", op.name(), type_words(*of), type_words(result));
                let gives = compute(*op, *of, result, &[a, b]);
                cases.push(case(asks, gives.map_or("undefined".into(), |[first, second]| format!("{first} {second}"))));
            }
        }
    }
    cases
}

/// @contract operation.kind tests
/// @contract operation.compute tests
#[test]
fn operations_give_the_same() {
    let cases = operations(&mut Rng::with_seed(2), Op::ALL, compute);
    assert!(cases.len() > 60_000);
    assert_same(&cases);
}

fn unsigned(of: Number) -> Number {
    Number { kind: TypeKind::Uint, ..of }
}

/// Mistakes that are easily made. Each of them has to be found by such cases.
///
/// @contract operation.compute tests
#[test]
fn a_wrong_definition_is_found() {
    let wrong: [(&str, Op, Compute); 6] = [
        ("shifts zeros in from above", Op::Shr, |op, of, result, given| compute(op, unsigned(of), result, given)),
        ("shifts by more than there is", Op::Shl, |op, of, result, given| {
            if given[1] as u32 >= of.bits() { Some([0, 0]) } else { compute(op, of, result, given) }
        }),
        ("compares without the sign", Op::Lt, |op, of, result, given| compute(op, unsigned(of), result, given)),
        ("divides the smallest number by -1", Op::Div, |op, of, result, given| {
            compute(op, of, result, given).or((of.read(given[1]) == -1).then_some([given[0], 0]))
        }),
        ("only notices a product that does not fit into 64 bits", Op::MulOverflow, |_, of, result, given| {
            let product = of.read(given[0]).wrapping_mul(of.read(given[1]));
            Some([result.write(product), u64::from(i64::try_from(product).is_err())])
        }),
        ("extends by the sign of what it becomes", Op::Cast, |op, of, result, given| {
            compute(op, Number { kind: result.kind, ..of }, result, given)
        }),
    ];
    for (what, op, wrong) in wrong {
        let differ = differences(&operations(&mut Rng::with_seed(3), &[op], wrong));
        assert!(!differ.is_empty(), "nothing shows that it {what}");
    }
    let differ = differences(&numbers(|of, bits| i128::from(of.write(bits.into())), |_, number| number as u64));
    assert!(differ.len() > 1_000, "only {} cases show that signs and sizes are ignored", differ.len());
}

/// Programs from both sources, and each function of them as the pass leaves it.
fn programs() -> Vec<(Program, Program)> {
    let mut random = Rng::with_seed(4);
    let mut programs: Vec<Program> = (0..400).map(|_| Program::random(&mut random)).collect();
    let mut others = ori_samples::Random::default();
    for _ in 0..200 {
        let graph = ori_samples::to_graph(&others.program(VARIABLES));
        let arguments = others.bytes().map(u64::from).into();
        programs.push(Program { functions: vec![("f".into(), graph)], arguments });
    }
    let mut pass = Sequence::new(&["prune"]).unwrap();
    let mut pruned = |program: &Program| {
        let functions = program.functions.iter();
        let functions = functions.map(|(symbol, graph)| (symbol.clone(), pass.run(&graph.view()).to_owned())).collect();
        Program { functions, arguments: program.arguments.clone() }
    };
    programs.into_iter().map(|program| (pruned(&program), program)).map(|(after, before)| (before, after)).collect()
}

const STEPS: u64 = 1_500;
const DEPTH: u32 = 8;

fn to_run(asks: &str, program: &Program) -> String {
    let mut words = vec![asks.to_string(), STEPS.to_string(), DEPTH.to_string(), program.functions[0].0.clone()];
    words.push(program.arguments.len().to_string());
    words.extend(program.arguments.iter().map(u64::to_string));
    words.push(program.functions.len().to_string());
    for (symbol, graph) in &program.functions {
        words.extend([symbol.clone(), Function::of(&graph.view()).words()]);
    }
    words.join(" ")
}

/// @contract run.trouble tests
/// @contract run.pass tests
/// @contract run.region tests
/// @contract run.world tests
/// @contract run.operation tests
/// @contract run.call tests
/// @contract prune.program tests
#[test]
fn programs_do_the_same_before_and_after_the_pass() {
    let mut cases = vec![];
    let mut ends: BTreeMap<String, u32> = BTreeMap::new();
    for (before, after) in programs() {
        let ended = before.run(STEPS, DEPTH);
        let mut words = ended.split(' ');
        let (how, bits) = (words.next().unwrap(), words.next());
        let how = if bits == Some("nothing") { "nothing" } else { how };
        *ends.entry(how.into()).or_default() += 1;
        cases.push(case(to_run("run", &before), ended));
        // Lean gets the program as it was and removes what nobody uses by itself.
        cases.push(case(to_run("run-pruned", &before), after.run(STEPS, DEPTH)));
    }
    let all = ["abort", "depth", "gives", "nothing", "steps", "undefined", "unknown"];
    assert!(
        all.iter().all(|how| ends.get(*how).is_some_and(|times| *times >= 5)),
        "the programs are too much alike: {ends:?}"
    );
    assert_same(&cases);
}

fn functions() -> impl Iterator<Item = (Graph, Graph)> {
    let both = programs().into_iter().flat_map(|(before, after)| before.functions.into_iter().zip(after.functions));
    both.map(|((_, before), (_, after))| (before, after))
}

/// @contract graph.region tests
/// @contract prune.needs tests
/// @contract prune.region tests
/// @contract prune.live tests
/// @contract prune.function tests
#[test]
fn the_pass_leaves_the_same() {
    let (mut asks, mut left) = (vec![], vec![]);
    let mut removed = 0;
    for (before, after) in functions() {
        removed += before.node_op.len() - after.node_op.len();
        asks.push(format!("prune {}", Function::of(&before.view()).words()));
        left.push(Function::of(&after.view()));
    }
    assert!(removed > 3_000, "only {removed} nodes were removed");
    for ((asked, left), answer) in asks.iter().zip(left).zip(answers(&asks)) {
        let answer = Function::read(&answer);
        assert_eq!(left.renumbered().words(), answer.renumbered().words(), "{asked}");
    }
}

/// What the definitions say about the places in a function.
struct Places {
    count: u32,
    /// For each value the first and the last place where it can be used.
    reaches: Vec<[u32; 3]>,
    /// Which value is used at which place.
    uses: Vec<[u32; 2]>,
}

impl Places {
    fn read(answer: &str) -> Places {
        let mut numbers = answer.split(' ').map(|word| word.parse().unwrap_or_else(|_| panic!("{answer}")));
        let count = numbers.next().unwrap();
        let reaches = (0..numbers.next().unwrap()).map(|_| std::array::from_fn(|_| numbers.next().unwrap())).collect();
        let uses = (0..numbers.next().unwrap()).map(|_| std::array::from_fn(|_| numbers.next().unwrap())).collect();
        assert_eq!(numbers.next(), None);
        Places { count, reaches, uses }
    }
}

/// Which value is used at which place.
fn uses(g: &GraphRef, order: &Order) -> Vec<[u32; 2]> {
    let by_nodes = g.nodes().flat_map(|node| g.inputs(node).iter().map(move |value| (value, node)));
    let by_nodes = by_nodes.map(|(value, node)| [value.0, order.node(node)]);
    let by_regions = g.regions().flat_map(|region| g.results(region).iter().map(move |value| (value, region)));
    by_nodes.chain(by_regions.map(|(value, region)| [value.0, order.end(region)])).collect()
}

/// @contract order.size tests
/// @contract order.reaches tests
/// @contract order.can_see tests
#[test]
fn the_same_is_in_sight_at_every_place() {
    let graphs: Vec<Graph> = functions().map(|(before, _)| before).take(500).collect();
    let asks: Vec<String> =
        graphs.iter().map(|graph| format!("places {}", Function::of(&graph.view()).words())).collect();
    let mut questions = 0;
    for ((graph, asked), answer) in graphs.iter().zip(&asks).zip(answers(&asks)) {
        let (g, mut places) = (graph.view(), Places::read(&answer));
        let order = Order::of(&g);
        assert_eq!(places.count, order.end(GraphRef::ROOT) + 1, "{asked}");
        let mut used = uses(&g, &order);
        used.sort_unstable();
        places.uses.sort_unstable();
        assert_eq!(used, places.uses, "{asked}");
        for value in g.values() {
            let seen = order.places_of(&g, value);
            for place in 0..places.count {
                let is_seen =
                    places.reaches.iter().any(|[of, first, last]| *of == value.0 && (first..=last).contains(&&place));
                assert_eq!(seen.contains(place), is_seen, "{value:?} at {place}: {asked}");
                questions += 1;
            }
        }
    }
    assert!(questions > 100_000, "only {questions} places were looked at");
}

/// Uses another value somewhere, lets a region give one value less and the next one more, or lets the function itself give one
/// less or one more.
fn harmed(random: &mut Rng, graph: &Graph) -> Graph {
    let mut graph = graph.clone();
    let other = Value(random.u32(..graph.value_type.len() as u32));
    let regions = graph.region_node.len();
    match random.u8(..4) {
        0 if !graph.input.is_empty() => {
            let at = random.usize(..graph.input.len());
            graph.input[at] = other;
        }
        1 if regions > 1 => {
            let region = random.usize(1..regions);
            let give = graph.region_results[region] > graph.region_results[region - 1];
            graph.region_results[region] -= u32::from(give);
        }
        2 => {
            let (own, is_less) = (random.usize(..graph.region_results[1] as usize), random.bool());
            let given = graph.result[own];
            graph.result.splice(own..own + 1, if is_less { vec![] } else { vec![given; 2] });
            graph.region_results[1..].iter_mut().for_each(|end| *end = if is_less { *end - 1 } else { *end + 1 });
        }
        _ => {
            let at = random.usize(..graph.result.len());
            graph.result[at] = other;
        }
    }
    graph
}

/// @contract check.in_order tests
/// @contract check.shape tests
/// @contract check.whole tests
#[test]
fn what_is_out_of_order_is_refused_by_both() {
    let mut random = Rng::with_seed(5);
    let sound: Vec<Graph> = functions().map(|(before, _)| before).collect();
    let harmed: Vec<Graph> =
        sound.iter().flat_map(|graph| [harmed(&mut random, graph), harmed(&mut random, graph)]).collect();
    let graphs: Vec<&Graph> = sound.iter().chain(&harmed).collect();
    let asks: Vec<String> =
        graphs.iter().map(|graph| format!("accepts {}", Function::of(&graph.view()).words())).collect();
    let mut refused = BTreeMap::new();
    for ((at, graph), answer) in graphs.iter().enumerate().zip(answers(&asks)) {
        let (g, order) = (graph.view(), Order::of(&graph.view()));
        let words: Vec<bool> =
            answer.split(' ').map(|word| word.parse().unwrap_or_else(|_| panic!("{answer}"))).collect();
        let [is_in_order, is_checked, stays] = words[..] else { panic!("{answer}") };
        let in_order =
            uses(&g, &order).iter().all(|[value, place]| order.places_of(&g, Value(*value)).contains(*place));
        assert_eq!(in_order, is_in_order, "{}", asks[at]);
        // The Rust code looks at types as well, so it refuses more. But nothing gets past it that the proofs rule out.
        let checked = check(&g);
        assert!(checked.is_err() || is_checked, "only Lean refuses {}", asks[at]);
        if at < sound.len() {
            assert!(checked.is_ok() && stays, "{checked:?}, {answer}: {}", asks[at]);
        }
        *refused.entry((in_order, is_checked, checked.is_ok())).or_insert(0) += 1;
    }
    let times = |all| refused.get(&all).copied().unwrap_or_default();
    assert!(
        times((true, true, true)) > sound.len()
            && times((false, false, false)) > 100
            && times((true, false, false)) > 50,
        "the harm is too much alike: {refused:?}"
    );
}
