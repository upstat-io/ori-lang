//! The check on the graph finds exactly what a check on the program itself finds, which follows every way by itself.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

use std::collections::{BTreeMap, BTreeSet};

use ori_check::{Problem, Variables};
use ori_graph::Span;
use ori_samples::{Expr, Kind, Program, Random, Stmt, VARIABLES, to_graph};

/// Whether each variable can be without a value, and where it can have got one. None where the program never gets.
type Held = [(bool, BTreeSet<u32>); VARIABLES];
type State = Option<Held>;

/// Stands for the place where a parameter is declared.
const PARAMETER: u32 = u32::MAX;

fn either(a: &State, b: &State) -> State {
    match (a, b) {
        (Some(a), Some(b)) => Some(std::array::from_fn(|v| (a[v].0 | b[v].0, &a[v].1 | &b[v].1))),
        (a, b) => a.clone().or(b.clone()),
    }
}

/// The statement, the variable, what is wrong and where the variable can have got its value before.
type Finding = (u32, u32, &'static str, BTreeSet<u32>);

struct Level {
    out: State,
    again: State,
}

struct Reference<'p> {
    program: &'p Program,
    levels: Vec<Level>,
    found: BTreeSet<Finding>,
}

impl Reference<'_> {
    fn read(&mut self, id: u32, variable: usize, state: &Held) {
        if let (true, set) = &state[variable] {
            self.found.insert((id, variable as u32, "unset", set.clone()));
        }
    }

    fn block(&mut self, block: &[Stmt], start: State) -> State {
        block.iter().fold(start, |state, stmt| self.stmt(stmt, state))
    }

    fn stmt(&mut self, Stmt { id, kind }: &Stmt, state: State) -> State {
        let mut held = state.clone()?;
        match kind {
            Kind::Set(to, expr) | Kind::Update(to, expr) => {
                match expr {
                    Expr::Variable(v) => self.read(*id, *v, &held),
                    Expr::Constant(_) => {}
                    Expr::Sum(a, b) => [a, b].into_iter().for_each(|v| self.read(*id, *v, &held)),
                }
                if let Kind::Update(..) = kind {
                    self.read(*id, *to, &held);
                }
                if !held[*to].1.is_empty() && !self.program.mutable[*to] {
                    self.found.insert((*id, *to as u32, "set again", held[*to].1.clone()));
                }
                held[*to].0 = false;
                held[*to].1.insert(*id);
                Some(held)
            }
            Kind::Mention(_) => Some(held),
            Kind::Log(v) => {
                self.read(*id, *v, &held);
                Some(held)
            }
            Kind::If((v, _), yes, no) => {
                self.read(*id, *v, &held);
                let yes = self.block(yes, state.clone());
                either(&yes, &self.block(no, state))
            }
            Kind::Loop(body) => {
                let (mut start, mut out) = (state, None);
                loop {
                    self.levels.push(Level { out: None, again: None });
                    let end = self.block(body, start.clone());
                    let level = self.levels.pop().unwrap();
                    out = either(&out, &level.out);
                    let next = either(&start, &either(&end, &level.again));
                    if next == start {
                        return out;
                    }
                    start = next;
                }
            }
            Kind::Block(body) => {
                self.levels.push(Level { out: None, again: None });
                let end = self.block(body, state);
                either(&end, &self.levels.pop().unwrap().out)
            }
            Kind::Break(n) => {
                let at = self.levels.len() - 1 - n;
                self.levels[at].out = either(&self.levels[at].out, &state);
                None
            }
            Kind::Continue(n) => {
                let at = self.levels.len() - 1 - n;
                self.levels[at].again = either(&self.levels[at].again, &state);
                None
            }
            Kind::Return(v) => {
                self.read(*id, *v, &held);
                None
            }
            Kind::Exit => None,
        }
    }
}

impl Reference<'_> {
    /// What the check is to find: for a variable without a value the first read alone, in the order of the source.
    fn findings(self) -> BTreeSet<Finding> {
        // In a loop the first rounds know less than the later ones.
        let mut all: BTreeMap<(u32, u32, &str), BTreeSet<u32>> = BTreeMap::new();
        for (id, variable, what, earlier) in self.found {
            all.entry((id, variable, what)).or_default().extend(earlier);
        }
        let mut first: BTreeMap<u32, u32> = BTreeMap::new();
        // The read behind the last statement has the number 0.
        let place = |id: u32| id.wrapping_sub(1);
        for (id, variable, _) in all.keys().filter(|(_, _, what)| *what == "unset") {
            let first = first.entry(*variable).or_insert(*id);
            *first = std::cmp::min_by_key(*first, *id, |id| place(*id));
        }
        all.retain(|(id, variable, what), _| *what != "unset" || first[variable] == *id);
        all.into_iter().map(|((id, variable, what), earlier)| (id, variable, what, earlier)).collect()
    }
}

#[test]
fn the_graph_shows_the_same_problems_as_the_program() {
    let mut random = Random::default();
    let mut seen = [0; 5];
    for round in 0..20_000 {
        let program = random.program(round % VARIABLES);
        let mut reference = Reference { program: &program, levels: vec![], found: BTreeSet::new() };
        let start = std::array::from_fn(|v| match v < program.parameters {
            true => (false, BTreeSet::from([PARAMETER])),
            false => (true, BTreeSet::new()),
        });
        if let Some(held) = reference.block(&program.body, Some(start)) {
            reference.read(0, 0, &held);
        }

        let graph = to_graph(&program);
        let g = graph.view();
        let place = |span: Span| if span.is_none() { PARAMETER } else { g.span_lo[span.index()] };
        let shown: BTreeSet<Finding> = Variables::new(&g)
            .mistakes()
            .iter()
            .map(|finding| {
                let what = match finding.problem {
                    Problem::Unset => "unset",
                    Problem::SetAgain => "set again",
                };
                (place(finding.span), finding.local, what, finding.earlier.iter().map(|span| place(*span)).collect())
            })
            .collect();
        assert_eq!(shown, reference.findings(), "program {round}\n{program:#?}\n{g}");

        let kinds: [fn(&Finding) -> bool; 4] = [
            |(_, _, what, earlier)| *what == "unset" && earlier.is_empty(),
            |(_, _, what, earlier)| *what == "unset" && !earlier.is_empty(),
            |(_, _, what, earlier)| *what == "set again" && earlier.len() == 1,
            |(_, _, what, earlier)| *what == "set again" && earlier.len() > 1,
        ];
        for (count, is_kind) in seen.iter_mut().zip(kinds) {
            *count += usize::from(shown.iter().any(is_kind));
        }
        seen[4] += usize::from(shown.is_empty());
    }
    assert!(seen.iter().all(|n| *n > 200), "the programs are too much alike: {seen:?}");
}
