//! Graphs built by hand: what they look like, what the checker lets through, and what survives a file.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

use std::path::PathBuf;

use ori_graph::{
    Builder, Event, EventKind, Exit, File, Flow, Graph, GraphRef, Holds, Item, ItemKind, Module, NONE, Node, Op,
    OpenError, Order, Region, Span, Target, Text, Type, TypeKind, Value, check,
};

fn i32_type(b: &mut Builder) -> Type {
    b.ty(TypeKind::Int, 4, "", &[])
}

/// `if a < b { b } else { a }`
fn max() -> Graph {
    let mut b = Builder::new();
    let (int, boolean, state) = (i32_type(&mut b), b.bool_type(), b.state_type());
    let (x, y, world) = (b.parameter(int), b.parameter(int), b.parameter(state));
    let less = b.value(Op::Lt, &[x, y], boolean);
    let choice = b.begin_choice(less, 2);
    b.end_region(choice.region(0), &[x]);
    b.end_region(choice.region(1), &[y]);
    let max = b.end_choice(choice);
    b.finish(&[b.output(max, 0), world]).to_owned()
}

/// `let mut r = 1; loop { r *= n; n -= 1; if n <= 1 { break r } }`
fn factorial() -> Graph {
    let mut b = Builder::new();
    let (int, boolean, state) = (i32_type(&mut b), b.bool_type(), b.state_type());
    let (n, world) = (b.parameter(int), b.parameter(state));
    let one = b.constant(int, 1);
    let body = b.begin_loop(&[one, n]);
    let (result, left) = (body.arg(0), body.arg(1));
    let product = b.value(Op::Mul, &[result, left], int);
    let less = b.value(Op::Sub, &[left, one], int);
    let again = b.value(Op::Gt, &[less, one], boolean);
    let after = b.end_loop(body, again, &[product, less], &[]);
    b.finish(&[b.output(after, 0), world]).to_owned()
}

/// A choice inside a loop that uses a parameter of the function, two regions further out.
fn nested() -> Graph {
    let mut b = Builder::new();
    let (int, boolean, state) = (i32_type(&mut b), b.bool_type(), b.state_type());
    let (n, limit, world) = (b.parameter(int), b.parameter(int), b.parameter(state));
    let body = b.begin_loop(&[n]);
    let held = body.arg(0);
    let big = b.value(Op::Gt, &[held, limit], boolean);
    let choice = b.begin_choice(big, 2);
    b.go_to(choice.region(0));
    let more = b.value(Op::Add, &[held, limit], int);
    b.end_region(choice.region(0), &[more]);
    b.end_region(choice.region(1), &[limit]);
    let choice = b.end_choice(choice);
    let next = b.output(choice, 0);
    let again = b.value(Op::Ne, &[next, limit], boolean);
    let after = b.end_loop(body, again, &[next], &[]);
    b.finish(&[b.output(after, 0), world]).to_owned()
}

#[test]
fn a_choice_takes_nothing_but_what_it_goes_by() {
    let graph = max();
    check(&graph.view()).unwrap();
    assert_eq!(
        graph.view().to_string(),
        "\
r0(v0: i32, v1: i32, v2: state)
  v3: bool = lt v0, v1
  v4: i32 = gamma v3
    r1()
      -> v0
    r2()
      -> v1
  -> v4, v2
"
    );
}

#[test]
fn a_loop_takes_only_what_changes() {
    let graph = factorial();
    check(&graph.view()).unwrap();
    assert_eq!(
        graph.view().to_string(),
        "\
r0(v0: i32, v1: state)
  v4: i32 = const 1
  v5: i32, v6: i32 = theta v4, v0
    r1(v2: i32, v3: i32)
      v7: i32 = mul v2, v3
      v8: i32 = sub v3, v4
      v9: bool = gt v8, v4
      -> v9, v7, v8
  -> v5, v1
"
    );
}

#[test]
fn a_region_sees_what_lies_around_it() {
    let graph = nested();
    let g = graph.view();
    check(&g).unwrap();
    // The regions are numbered breadth first, and each knows its node.
    let owners: Vec<Node> = g.regions().map(|r| g.region_node[r.index()]).collect();
    assert_eq!(owners[0], Node::NONE);
    assert!(owners[1..].is_sorted());
    // Two regions further in, `limit` is still the parameter itself.
    let limit = g.arg(GraphRef::ROOT, 1);
    assert_eq!(g.results(Region(3)), [limit]);
    let inside = g.nodes_in(Region(2)).next().unwrap();
    assert_eq!(g.inputs(inside), [g.arg(Region(1), 0), limit]);
}

#[test]
fn the_order_says_what_lies_where() {
    let graph = nested();
    let g = graph.view();
    let order = Order::of(&g);
    let [repetition, big, choice, again, more] = [0, 1, 2, 3, 4].map(Node);
    assert_eq!([repetition, choice, more].map(|node| g.op(node)), [Op::Theta, Op::Gamma, Op::Add]);
    // The loop, its first two nodes, the inner choice with an end for each of its two regions, the last node, and the
    // ends of the body and of the function.
    assert_eq!([repetition, big, choice, more, again].map(|node| order.node(node)), [0, 1, 2, 3, 6]);
    assert_eq!([0, 1, 2, 3].map(|region| order.start(Region(region))), [0, 1, 3, 5]);
    assert_eq!([0, 1, 2, 3].map(|region| order.end(Region(region))), [8, 7, 4, 5]);
    assert_eq!([repetition, big, choice, more, again].map(|node| order.behind(node)), [8, 2, 6, 4, 7]);

    let sum = order.places_of(&g, g.output(more, 0));
    assert!(sum.contains(order.end(Region(2))), "the region that makes it can give it");
    assert!(!sum.contains(order.node(more)), "nothing sees what it makes itself");
    assert!(!sum.contains(order.end(Region(3))), "the other region of the choice cannot see it");
    assert!(!sum.contains(order.node(again)), "and neither can what comes after the choice");
    let variable = order.places_of(&g, g.arg(Region(1), 0));
    assert!(variable.contains(order.end(Region(3))));
    assert!(!variable.contains(order.end(GraphRef::ROOT)), "a loop's variable is only known inside");
}

#[test]
fn a_name_from_elsewhere_can_be_declared_with_two_types() {
    let mut b = Builder::new();
    let (int, long, state) = (i32_type(&mut b), b.ty(TypeKind::Int, 8, "", &[]), b.state_type());
    let (n, m, world) = (b.parameter(int), b.parameter(long), b.parameter(state));
    let [of_int, of_long] = [int, long].map(|ty| b.ty(TypeKind::Function, 0, "abs", &[ty, ty]));
    let functions = [of_int, of_long, of_int].map(|ty| b.context("abs", ty));
    assert_eq!(functions[0], functions[2]);
    let first = b.node(Op::Call, 0, &[functions[0], n, world], &[int, state]);
    let second = b.node(Op::Call, 0, &[functions[1], m, b.output(first, 1)], &[long, state]);
    let graph = b.finish(&[b.output(first, 0), b.output(second, 1)]).to_owned();
    check(&graph.view()).unwrap();
    assert_eq!(graph.view().context.len(), 2);
}

#[test]
fn a_loop_can_give_something_it_does_not_keep() {
    let mut b = Builder::new();
    let (int, boolean, state) = (i32_type(&mut b), b.bool_type(), b.state_type());
    let (n, world) = (b.parameter(int), b.parameter(state));
    let body = b.begin_loop(&[n]);
    let half = b.value(Op::Sub, &[body.arg(0), n], int);
    let square = b.value(Op::Mul, &[half, half], int);
    let again = b.value(Op::Ne, &[half, square], boolean);
    let after = b.end_loop(body, again, &[half], &[square]);
    assert_eq!(b.outputs(after).len(), 2);
    let graph = b.finish(&[b.output(after, 1), world]);
    check(&graph).unwrap();
    assert_eq!(
        graph.to_string(),
        "\
r0(v0: i32, v1: state)
  v4: i32 = undef
  v5: i32, v6: i32 = theta v0, v4
    r1(v2: i32, v3: i32)
      v7: i32 = sub v2, v0
      v8: i32 = mul v7, v7
      v9: bool = ne v7, v8
      -> v9, v7, v8
  -> v6, v1
"
    );
}

/// How many regions lie inside each other.
fn depth(g: &GraphRef, region: Region) -> usize {
    let inner = g.nodes_in(region).flat_map(|node| g.regions_of(node));
    1 + inner.map(|region| depth(g, region)).max().unwrap_or(0)
}

/// A hundred times `if n < 9 { <leave> }`, one after another.
fn tests_in_a_row(leave: Exit) -> Graph {
    let mut flow = Flow::new();
    let (int, boolean, state) = (i32_type(&mut flow.builder), flow.builder.bool_type(), flow.builder.state_type());
    let (n, world) = (flow.builder.parameter(int), flow.builder.parameter(state));
    flow.set(Flow::STATE, world);
    flow.set(Flow::RESULT, n);
    for _ in 0..100 {
        let nine = flow.builder.constant(int, 9);
        let test = flow.builder.value(Op::Lt, &[n, nine], boolean);
        let fork = flow.fork(test, 2);
        flow.enter(&fork, 1);
        let ended = flow.builder.value(Op::Abort, &[flow.state()], state);
        flow.set(Flow::STATE, ended);
        let left = flow.jump(leave);
        flow.leave(&fork, Err(left));
        flow.enter(&fork, 0);
        flow.leave(&fork, Ok(()));
        flow.join(fork).unwrap();
    }
    let graph = flow.finish(Ok(()), int);
    check(&graph).unwrap();
    graph.to_owned()
}

#[test]
fn ways_that_end_the_program_do_not_nest_what_follows() {
    assert_eq!(depth(&tests_in_a_row(Exit::Never).view(), GraphRef::ROOT), 2);
    assert_eq!(depth(&tests_in_a_row(Exit::Out(Flow::FUNCTION)).view(), GraphRef::ROOT), 101);
}

/// So many labelled blocks inside each other. The innermost code can leave each of them, and behind each of them a
/// variable is counted up.
fn labels_in_each_other(count: u32) -> Graph {
    let mut flow = Flow::new();
    let (int, boolean, state) = (i32_type(&mut flow.builder), flow.builder.bool_type(), flow.builder.state_type());
    let (n, world) = (flow.builder.parameter(int), flow.builder.parameter(state));
    flow.set(Flow::STATE, world);
    let sum = flow.declare("sum", int, true);
    flow.init(sum, n);
    let blocks: Vec<_> = (0..count).map(|_| flow.begin_block()).collect();
    let targets: Vec<Target> = blocks.iter().map(|block| block.target()).collect();
    for (at, target) in targets.into_iter().enumerate() {
        let number = flow.builder.constant(int, at as u64);
        let test = flow.builder.value(Op::Eq, &[n, number], boolean);
        let fork = flow.fork(test, 2);
        flow.enter(&fork, 1);
        flow.assign(sum, number);
        let left = flow.jump(Exit::Out(target));
        flow.leave(&fork, Err(left));
        flow.enter(&fork, 0);
        flow.leave(&fork, Ok(()));
        flow.join(fork).unwrap();
    }
    for block in blocks.into_iter().rev() {
        flow.end_block(block, Ok(())).unwrap();
        let (held, one) = (flow.read(sum), flow.builder.constant(int, 1));
        let more = flow.builder.value(Op::Add, &[held, one], int);
        flow.assign(sum, more);
    }
    let result = flow.read(sum);
    flow.set(Flow::RESULT, result);
    let graph = flow.finish(Ok(()), int);
    check(&graph).unwrap();
    graph.to_owned()
}

#[test]
fn blocks_inside_each_other_add_up_and_do_not_multiply() {
    let [few, more, most] = [100, 200, 400].map(labels_in_each_other);
    for (what, count) in [
        ("nodes", (|g| g.node_op.len()) as fn(&Graph) -> usize),
        ("inputs", |g| g.input.len()),
        ("results", |g| g.result.len()),
        ("events", |g| g.event_kind.len()),
        ("stretches", |g| g.stretch_region.len()),
        ("ways", |g| g.way_to.len()),
    ] {
        let (few, more, most) = (count(&few), count(&more), count(&most));
        assert_eq!(most - more, 2 * (more - few), "{what}: {few}, {more}, {most}");
    }
}

#[test]
fn the_code_is_noted_in_stretches() {
    // let mut x = n; while x < 9 { if n < 9 { x = n; continue } x += 1 } x
    let mut flow = Flow::new();
    let (int, boolean, state) = (i32_type(&mut flow.builder), flow.builder.bool_type(), flow.builder.state_type());
    let (n, world) = (flow.builder.parameter(int), flow.builder.parameter(state));
    flow.set(Flow::STATE, world);
    let x = flow.declare("x", int, true);
    flow.init(x, n);
    let round = flow.begin_loop(&[x]);
    let nine = flow.builder.constant(int, 9);
    let held = flow.read(x);
    let leave_if_not = |flow: &mut Flow, value: Value, to: Exit| {
        let test = flow.builder.value(Op::Lt, &[value, nine], boolean);
        let fork = flow.fork(test, 2);
        flow.enter(&fork, 0);
        let left = flow.jump(to);
        flow.leave(&fork, Err(left));
        flow.enter(&fork, 1);
        flow.leave(&fork, Ok(()));
        flow.join(fork).unwrap();
    };
    leave_if_not(&mut flow, held, Exit::Out(round.target()));
    let block = flow.begin_block();
    leave_if_not(&mut flow, n, Exit::Out(block.target()));
    flow.assign(x, n);
    let left = flow.jump(Exit::Again(round.target()));
    flow.end_block(block, Err(left)).unwrap();
    let one = flow.builder.constant(int, 1);
    let held = flow.held(x);
    let more = flow.builder.value(Op::Add, &[held, one], int);
    flow.update(x, more);
    flow.end_loop(round, Ok(())).unwrap();
    let result = flow.read(x);
    flow.set(Flow::RESULT, result);
    let graph = flow.finish(Ok(()), int);
    check(&graph).unwrap();

    use EventKind::{Assign, Declare, Init, Merge, Read, Update};
    let stretches = 0..graph.stretch_region.len() as u32;
    let events: Vec<Vec<EventKind>> =
        stretches.map(|stretch| graph.events_in(stretch).map(|at| graph.event(at).kind).collect()).collect();
    // Before the loop, the test of the loop, out of it, the inner test, past the inner block, the block, behind it, and
    // behind the loop.
    let expected: [&[EventKind]; 8] =
        [&[Declare, Init], &[Merge, Read], &[], &[], &[], &[Assign], &[Update], &[Merge, Read]];
    assert_eq!(events, expected);
    let ways: Vec<(u32, u32)> = graph.ways().collect();
    let around = [(6, 1), (5, 1)];
    assert_eq!(ways, [&[(0, 1), (1, 2), (1, 3), (3, 4), (3, 5), (4, 6)][..], &around, &[(2, 7), (7, NONE)]].concat());
}

#[test]
fn building_twice_gives_the_same_columns() {
    assert_eq!(nested(), nested());
    assert_ne!(max(), nested());
}

#[test]
fn a_broken_graph_is_found() {
    type Harm = fn(&mut Graph);
    let harms: [(&str, Harm); 23] = [
        ("n2 in r1 uses v9, which n4 only makes later", |g| g.input[2] = Value(9)),
        ("n1 in r0 uses v5, which n1 only makes later", |g| g.input[0] = Value(5)),
        ("r0 gives v7 from r1, which does not lie around it", |g| g.result[0] = Value(7)),
        ("a variable holds v7 in r0, and only r1 knows it", |g| g.event_value[0] = Value(7)),
        ("points at 99", |g| g.result[0] = Value(99)),
        ("does not end on a bool", |g| g.result[2] = Value(2)),
        ("do not fit", |g| g.value_type[7] = Type(1)),
        ("is a neg whose inputs", |g| g.node_op[2] = Op::Neg),
        ("backwards", |g| g.node_inputs[1] = 9),
        ("differ in length", |g| g.node_span.truncate(1)),
        ("belongs to a node", |g| g.region_node[0] = Node(0)),
        ("does not hold r1", |g| g.node_op[1] = Op::Const),
        ("n0 is a gamma and has no region", |g| (g.node_op[0], g.node_arg[0]) = (Op::Gamma, 99)),
        ("does not have exactly one value to choose by", |g| g.node_op[1] = Op::Gamma),
        ("not valid UTF-8", |g| g.text = vec![0xff]),
        ("does not know", |g| g.value_def[2] = 0),
        ("way_to points at 7", |g| (g.way_from, g.way_to) = (vec![0], vec![7])),
        ("stretch_events does not cover its table", |g| g.stretch_events[1] = 0),
        ("the function has no state", |g| g.value_type[1] = g.value_type[0]),
        ("must take the state last", |g| g.value_type[0] = g.value_type[1]),
        ("a result and the state, and it gives [v1]", |g| {
            g.result.remove(0);
            g.region_results[1..].iter_mut().for_each(|end| *end -= 1);
        }),
        ("a result and the state, and it gives [v5, v5, v1]", |g| {
            g.result.insert(0, g.result[0]);
            g.region_results[1..].iter_mut().for_each(|end| *end += 1);
        }),
        ("a result and the state, and it gives [v1, v1]", |g| g.result[0] = g.result[1]),
    ];
    for (message, harm) in harms {
        let mut graph = factorial();
        graph.text_start = vec![0, 1];
        graph.text = vec![b'x'];
        graph.local_name = vec![Text(0)];
        graph.local_type = vec![Type(0)];
        graph.local_span = vec![Span::NONE];
        graph.local_mutable = vec![0];
        graph.local_parameter = vec![NONE];
        graph.event_kind = vec![EventKind::Assign];
        graph.event_local = vec![0];
        graph.event_value = vec![Value(0)];
        graph.event_span = vec![Span::NONE];
        graph.stretch_events = vec![0, 1];
        check(&graph.view()).unwrap();
        harm(&mut graph);
        let found = check(&graph.view()).expect_err(message).to_string();
        assert!(found.contains(message), "{message:?} is not in {found:?}");
    }
}

/// A function with something in every column: a loop, a choice, a constant, a call, a variable that holds different things
/// on different ways, and code that a macro has written.
fn full() -> Graph {
    let mut b = Builder::new();
    let (int, boolean, state) = (i32_type(&mut b), b.bool_type(), b.state_type());
    let function = b.ty(TypeKind::Function, 0, "fn(i32) -> i32", &[int, int]);
    let called = b.context("called", function);
    let (n, world) = (b.parameter(int), b.parameter(state));
    let file = b.text("src/main.rs");
    let call_site = b.span(file, 50, 60, Span::NONE);
    let place = b.span(file, 7, 12, call_site);
    b.at(place);
    let held = b.local("held", int, true, Some(0));
    b.event(EventKind::Declare, held, Some(n));
    let before = b.last_stretch();
    let body = b.begin_loop(&[n, world]);
    let round = b.begin_stretch();
    b.way(before, Some(round));
    let one = b.constant(int, 1);
    let less = b.value(Op::Sub, &[body.arg(0), one], int);
    let is_more = b.value(Op::Gt, &[less, one], boolean);
    let choice = b.begin_choice(is_more, 2);
    b.go_to(choice.region(0));
    let calls = b.begin_stretch();
    let call = b.node(Op::Call, 0, &[called, less, body.arg(1)], &[int, state]);
    b.event(EventKind::Assign, held, Some(b.output(call, 0)));
    b.end_region(choice.region(0), &[b.output(call, 0), b.output(call, 1)]);
    b.go_to(choice.region(1));
    let goes_on = b.begin_stretch();
    b.end_region(choice.region(1), &[less, body.arg(1)]);
    let choice = b.end_choice(choice);
    let next = [b.output(choice, 0), b.output(choice, 1)];
    let behind = b.begin_stretch();
    for side in [calls, goes_on] {
        b.way(round, Some(side));
        b.way(side, Some(behind));
    }
    b.event(EventKind::Merge, held, Some(next[0]));
    b.way(behind, Some(round));
    let after = b.end_loop(body, is_more, &next, &[]);
    let last = b.begin_stretch();
    b.way(behind, Some(last));
    b.way(last, None);
    let graph = b.finish(&[b.output(after, 0), b.output(after, 1)]);
    check(&graph).unwrap();
    graph.to_owned()
}

/// Where column number `at` lies in the file of a module, together with how long it is.
fn column_in(file: &[u8], at: usize) -> (usize, usize) {
    // The list behind the header has the first byte and the length of each column, first for the columns of the items.
    let columns = u32::from_le_bytes(file[12..16].try_into().unwrap()) as usize;
    let entry = 24 + 16 * (columns - GraphRef::COLUMNS.len() + at);
    let number = |at: usize| u64::from_le_bytes(file[at..at + 8].try_into().unwrap()) as usize;
    (number(entry), number(entry + 8))
}

/// Each number that stands for a row of a table is looked at: none leads out of the graph, wherever it stands.
#[test]
fn no_number_leads_out_of_a_graph() {
    let scratch = Scratch::new("astray");
    let mut module = Module::default();
    let graph = full();
    module.add(Item { kind: ItemKind::Function, path: "full", symbol: "full", exported: false }, &graph.view());
    let mut good = vec![];
    module.write(&mut good).unwrap();
    let mut looked_at = 0;
    for (at, column) in GraphRef::COLUMNS.iter().enumerate().filter(|(_, column)| column.holds != Holds::Property) {
        let (first, length) = column_in(&good, at);
        assert!(length > 0, "there is nothing in {}", column.name);
        for number in (first..first + length).step_by(4) {
            for wrong in [1 << 20, u32::MAX - 1] {
                let mut bytes = good.clone();
                bytes[number..number + 4].copy_from_slice(&u32::to_le_bytes(wrong));
                std::fs::write(&scratch.0, bytes).unwrap();
                let file = File::open(&scratch.0).unwrap();
                let row = (number - first) / 4;
                // What an operation has to know besides its inputs is a row for some of them only.
                let is_free =
                    column.name == "node_arg" && !matches!(graph.node_op[row], Op::Gamma | Op::Theta | Op::Const);
                assert_eq!(check(&file.view().graph(0)).is_ok(), is_free, "{} has {wrong} in row {row}", column.name);
                looked_at += 1;
            }
        }
    }
    assert!(looked_at > 250, "only {looked_at} numbers were looked at");
}

#[test]
fn a_region_of_a_choice_has_no_arguments() {
    let mut graph = max();
    // The second parameter becomes the state, and what was the state goes to the first region of the choice.
    graph.value_type[1] = graph.value_type[2];
    (graph.input[1], graph.region_args[1], graph.value_def[2]) = (Value(0), 2, 1);
    graph.result[1] = Value(1);
    let found = check(&graph.view()).unwrap_err().to_string();
    assert_eq!(found, "r1 belongs to the choice n1 and has arguments");
}

/// A file in this project's scratch folder that is removed at the end.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.local/graph-tests");
        std::fs::create_dir_all(&folder).unwrap();
        Scratch(folder.join(format!("{name}-{}.graph", std::process::id())))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        #[expect(clippy::let_underscore_must_use, reason = "a test that failed may not have written it")]
        let _ = std::fs::remove_file(&self.0);
    }
}

fn module() -> Module {
    let mut module = Module::default();
    for (path, graph) in [("krate::max", max()), ("krate::factorial", factorial()), ("krate::nested", nested())] {
        let symbol = path.replace("::", "_");
        let item = Item { kind: ItemKind::Function, path, symbol: &symbol, exported: path.ends_with("max") };
        module.add(item, &graph.view());
    }
    module
}

#[test]
fn a_file_holds_the_same_columns_as_memory() {
    let scratch = Scratch::new("same");
    let module = module();
    module.save(&scratch.0).unwrap();
    let file = File::open(&scratch.0).unwrap();
    let read = file.view();
    assert_eq!(read.len(), 3);
    for (at, graph) in [max(), factorial(), nested()].iter().enumerate() {
        check(&read.graph(at)).unwrap();
        assert_eq!(read.graph(at), graph.view());
        assert_eq!(read.item(at).symbol, module.view().item(at).symbol);
        assert_eq!(read.item(at).exported, at == 0);
    }
}

#[test]
fn an_open_file_stays_as_it_is_while_another_takes_its_place() {
    let scratch = Scratch::new("replaced");
    module().save(&scratch.0).unwrap();
    let file = File::open(&scratch.0).unwrap();
    Module::default().save(&scratch.0).unwrap();
    assert_eq!(file.view().graph(2), nested().view());
    assert!(File::open(&scratch.0).unwrap().view().is_empty());
}

#[test]
fn nothing_is_left_of_a_file_that_cannot_be_put_in_place() {
    let scratch = Scratch::new("in-the-way");
    std::fs::create_dir(&scratch.0).unwrap();
    module().save(&scratch.0).unwrap_err();
    let name = scratch.0.file_name().unwrap().to_str().unwrap();
    let entries = std::fs::read_dir(scratch.0.parent().unwrap()).unwrap();
    let left: Vec<String> = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    std::fs::remove_dir(&scratch.0).unwrap();
    assert_eq!(left.iter().filter(|left| left.starts_with(name)).collect::<Vec<_>>(), [name]);
}

#[test]
fn a_file_that_does_not_fit_is_refused() {
    let scratch = Scratch::new("refused");
    let mut good = vec![];
    module().write(&mut good).unwrap();
    let open = |bytes: &[u8]| {
        std::fs::write(&scratch.0, bytes).unwrap();
        File::open(&scratch.0).map(|_| ())
    };
    let changed = |at: usize, byte: u8| {
        let mut bytes = good.clone();
        bytes[at] = byte;
        bytes
    };
    open(&good).unwrap();
    assert!(matches!(open(b"something else"), Err(OpenError::Other)));
    assert!(matches!(open(&changed(8, 99)), Err(OpenError::Version { format: 99 })));
    assert!(matches!(open(&changed(16, !good[16])), Err(OpenError::Version { .. })));
    assert!(matches!(open(&good[..good.len() - 1]), Err(OpenError::Damaged)));
    assert!(matches!(open(&changed(12, 1)), Err(OpenError::Damaged)));
    // Every single operation is looked at: no byte that is not an operation gets in.
    let ops = good.windows(3).position(|w| w == [Op::Lt as u8, Op::Gamma as u8, Op::Const as u8]).unwrap();
    assert!(matches!(open(&changed(ops, 200)), Err(OpenError::Damaged)));
}

#[test]
fn places_variables_and_texts_are_kept() {
    let mut b = Builder::new();
    let (int, state) = (i32_type(&mut b), b.state_type());
    let (x, world) = (b.parameter(int), b.parameter(state));
    let (main, macros) = (b.text("src/main.rs"), b.text("src/macros.rs"));
    let call_site = b.span(main, 50, 60, Span::NONE);
    let place = b.span(macros, 7, 12, call_site);
    b.at(place);
    let local = b.local("total", int, true, None);
    b.event(EventKind::Declare, local, None);
    let sum = b.value(Op::Add, &[x, x], int);
    b.event(EventKind::Init, local, Some(sum));
    let g = b.finish(&[sum, world]);
    check(&g).unwrap();
    assert_eq!(g.text_of(g.local_name[0]), "total");
    let events: Vec<Event> = g.events().collect();
    let expected = |kind, value| Event { kind, local, value, span: place };
    assert_eq!(events, [expected(EventKind::Declare, Value::NONE), expected(EventKind::Init, sum)]);
    let place = g.node_span[0];
    assert_eq!(g.text_of(g.span_file[place.index()]), "src/macros.rs");
    let origin = g.span_origin[place.index()];
    assert_eq!((g.text_of(g.span_file[origin.index()]), g.span_lo[origin.index()]), ("src/main.rs", 50));
}
