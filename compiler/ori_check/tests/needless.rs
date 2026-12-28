//! What the graph shows as needless is exactly what a search through the steps of the program itself shows, which tries
//! every way anew for each place.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

use std::collections::BTreeSet;

use ori_check::{Needless, Variables, endless};
use ori_graph::{EventKind, GraphRef, Op, Span};
use ori_samples::{Act, Program, Random, Step, Steps, VARIABLES, to_graph};

/// The variable, what is needless about it, and the statements where it is given a value and where it gets another.
type Finding = (usize, &'static str, u32, u32);

fn is_write(act: Act, variable: usize) -> bool {
    act == Act::Set(variable) || act == Act::Update(variable)
}

fn is_look(act: Act, variable: usize) -> bool {
    act == Act::Read(variable) || act == Act::Mention(variable)
}

/// Whether anything can look at what a variable holds behind a step, before it gets something else.
fn is_needed(steps: &Steps, step: usize, variable: usize) -> bool {
    let ends = |step: &Step| step.act == Act::Set(variable);
    steps.after(step, ends).iter().zip(&steps.all).any(|(found, step)| *found && is_look(step.act, variable))
}

fn reference(program: &Program) -> BTreeSet<Finding> {
    let mut steps = Steps::of(program);
    // Something that comes before the first step, so that what follows it is all that the program can get to.
    steps.all.push(Step { id: 0, act: Act::Nothing, next: vec![steps.first] });
    let before = steps.all.len() - 1;
    let order = steps.in_order();
    let mut found = BTreeSet::new();
    for variable in 0..VARIABLES {
        let is_parameter = variable < program.parameters;
        let is_looked_at = order.iter().any(|step| is_look(steps.all[*step].act, variable));
        let writes: Vec<usize> =
            order.iter().copied().filter(|step| is_write(steps.all[*step].act, variable)).collect();
        if !is_looked_at {
            found.insert((variable, "variable", 0, 0));
        } else if is_parameter && !is_needed(&steps, before, variable) {
            found.insert((variable, "argument", 0, 0));
        }
        let mut changes_again = is_parameter && !writes.is_empty();
        for (at, write) in writes.iter().enumerate() {
            let after = steps.after(*write, |_| false);
            changes_again |= writes.iter().any(|write| after[*write]);
            if !is_needed(&steps, *write, variable) {
                let next = writes[at + 1..].iter().find(|write| after[**write]);
                let next = next.map_or(0, |next| steps.all[*next].id);
                found.insert((variable, "value", steps.all[*write].id, next));
            }
        }
        if program.mutable[variable] && !changes_again && (is_parameter || !writes.is_empty()) {
            found.insert((variable, "mut", 0, 0));
        }
    }
    found
}

#[test]
fn the_graph_shows_the_same_needless_things_as_the_program() {
    let mut random = Random::default();
    let mut seen = [0; 6];
    for round in 0..20_000 {
        let program = random.program(round % (VARIABLES + 1));
        let graph = to_graph(&program);
        let g = graph.view();
        let place = |span: Span| g.span_lo[span.index()];
        let shown: Vec<Finding> = Variables::new(&g)
            .needless()
            .into_iter()
            .map(|(local, needless)| {
                let (what, given, next) = match needless {
                    Needless::Variable => ("variable", 0, 0),
                    Needless::Argument => ("argument", 0, 0),
                    Needless::Value { given, next } => ("value", place(given), next.map_or(0, place)),
                    Needless::Mut => ("mut", 0, 0),
                };
                (local as usize, what, given, next)
            })
            .collect();
        let found: BTreeSet<Finding> = shown.iter().copied().collect();
        assert_eq!(found, reference(&program), "program {round}\n{program:#?}\n{g}");
        assert_eq!(found.len(), shown.len(), "nothing is found twice");

        let kinds: [fn(&Finding) -> bool; 5] = [
            |(_, what, ..)| *what == "variable",
            |(_, what, ..)| *what == "argument",
            |(_, what, _, next)| *what == "value" && *next == 0,
            |(_, what, _, next)| *what == "value" && *next != 0,
            |(_, what, ..)| *what == "mut",
        ];
        for (count, is_kind) in seen.iter_mut().zip(kinds) {
            *count += usize::from(shown.iter().any(is_kind));
        }
        seen[5] += usize::from(shown.is_empty());
    }
    assert!(seen.iter().all(|n| *n > 200), "the programs are too much alike: {seen:?}");
}

/// Whether the program can get back to a step, or to its end, without one of the steps for which `ends` holds.
fn gets_past(steps: &Steps, exit_is_a_way_out: bool, ends: impl Fn(&Step) -> bool + Copy) -> bool {
    let first = steps.first;
    if ends(&steps.all[first]) {
        return false;
    }
    let reached = steps.after(first, ends);
    let is_out = |step: usize| step == Steps::END || (exit_is_a_way_out && steps.all[step].next.is_empty());
    let mut passed = (0..steps.all.len()).filter(|step| (*step == first || reached[*step]) && !ends(&steps.all[*step]));
    passed.any(|step| is_out(step) || steps.after(step, ends)[step])
}

/// The stretches that end with a call that ends the program, in their order.
fn exits(graph: &GraphRef) -> Vec<u32> {
    // Every other call has an argument between the function and the state.
    let is_exit = |call: &_| graph.op(*call) == Op::Call && graph.inputs(*call).len() == 2;
    let homes = graph.nodes().filter(is_exit).map(|call| graph.home(graph.output(call, 0)));
    let last_of = |home| graph.stretch_region.iter().rposition(|region| *region == home).unwrap() as u32;
    let mut exits: Vec<u32> = homes.map(last_of).collect();
    exits.sort_unstable();
    assert!(graph.ways().all(|(from, _)| exits.binary_search(&from).is_err()), "nothing comes after an exit");
    exits
}

#[test]
fn the_graph_shows_whether_a_program_gets_past_certain_calls() {
    let mut random = Random::default();
    let mut seen = [0; 3];
    for round in 0..20_000 {
        let program = random.program(VARIABLES);
        let graph = to_graph(&program);
        let g = graph.view();
        // Some of the places that read a variable stand for calls of the function to itself.
        let every = 1 + random.below(4) as u32;
        let is_call = |id: u32| id != 0 && id.is_multiple_of(every);
        let mut calls: Vec<(u32, u32)> = vec![];
        for stretch in 0..g.stretch_region.len() as u32 {
            for event in g.events_in(stretch).map(|at| g.event(at)) {
                let id = g.span_lo.get(event.span.index()).copied().unwrap_or(0);
                if event.kind == EventKind::Read && is_call(id) {
                    calls.push((stretch, id));
                }
            }
        }
        let stretches: Vec<u32> = calls.iter().map(|(stretch, _)| *stretch).collect();
        let exit_is_a_way_out = random.below(2) == 0;
        let last = if exit_is_a_way_out { exits(&g) } else { vec![] };
        let shown: BTreeSet<u32> = endless(&g, &stretches, &last).into_iter().map(|at| calls[at].1).collect();

        let steps = Steps::of(&program);
        let ends = |step: &Step| matches!(step.act, Act::Read(_)) && is_call(step.id);
        let reached = steps.after(steps.first, ends);
        let is_reached = |step: usize| step == steps.first || (reached[step] && !ends(&steps.all[steps.first]));
        let expected: BTreeSet<u32> = match gets_past(&steps, exit_is_a_way_out, ends) {
            true => BTreeSet::new(),
            false => (0..steps.all.len())
                .filter(|step| is_reached(*step) && ends(&steps.all[*step]))
                .map(|step| steps.all[step].id)
                .collect(),
        };
        assert_eq!(shown, expected, "program {round}, calls: {calls:?}\n{program:#?}\n{g}");
        seen[shown.len().min(2)] += 1;
    }
    assert!(seen.iter().all(|n| *n > 200), "the programs are too much alike: {seen:?}");
}
