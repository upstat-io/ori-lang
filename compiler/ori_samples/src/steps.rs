//! What a program does with its variables, as single steps, and which of them can come after which. Whoever has worked
//! something out from the graph of a program can compare it with what these steps say.

use std::mem;

use crate::program::{Expr, Kind, Program, Stmt};

/// What a step does with a variable.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Nothing,
    Read(usize),
    Mention(usize),
    Set(usize),
    Update(usize),
}

#[derive(Debug)]
pub struct Step {
    /// The number of its statement, or 0 behind the last one.
    pub id: u32,
    pub act: Act,
    /// The steps that can come next. Behind a condition, that for where it does not hold comes first. There is none
    /// where the program ends.
    pub next: Vec<usize>,
}

pub struct Steps {
    pub all: Vec<Step>,
    pub first: usize,
}

struct Level {
    /// Where it begins, if it is a loop.
    start: usize,
    behind: usize,
}

struct Make {
    all: Vec<Step>,
    levels: Vec<Level>,
}

impl Steps {
    /// Where a function gives back its result.
    pub const END: usize = 0;

    pub fn of(program: &Program) -> Steps {
        let mut make = Make { all: vec![], levels: vec![] };
        let end = make.step(0, Act::Nothing, vec![]);
        // What is not returned before is what the first variable holds.
        let result = make.step(0, Act::Read(0), vec![end]);
        let first = make.block(&program.body, result);
        Steps { all: make.all, first }
    }

    /// Whether each step can come after this one, at once or later. Those behind a step for which `ends` holds only
    /// count if there is another way to them.
    pub fn after(&self, step: usize, ends: impl Fn(&Step) -> bool) -> Vec<bool> {
        let mut found = vec![false; self.all.len()];
        let mut open = self.all[step].next.clone();
        while let Some(step) = open.pop() {
            if !mem::replace(&mut found[step], true) && !ends(&self.all[step]) {
                open.extend(&self.all[step].next);
            }
        }
        found
    }

    /// The steps that the program can get to, in the order that rustc goes by: each comes before those that it leads
    /// to, unless the way goes back to the beginning of a loop, and what follows a condition that does not hold comes
    /// before what follows if it holds.
    pub fn in_order(&self) -> Vec<usize> {
        let (mut order, mut seen) = (vec![], vec![false; self.all.len()]);
        self.finish(self.first, &mut seen, &mut order);
        order.reverse();
        order
    }

    /// Adds a step behind all that it leads to.
    fn finish(&self, step: usize, seen: &mut [bool], order: &mut Vec<usize>) {
        if !mem::replace(&mut seen[step], true) {
            self.all[step].next.iter().rev().for_each(|next| self.finish(*next, seen, order));
            order.push(step);
        }
    }
}

/// Everything is made from its end to its beginning, so that what comes next is known.
impl Make {
    fn step(&mut self, id: u32, act: Act, next: Vec<usize>) -> usize {
        self.all.push(Step { id, act, next });
        self.all.len() - 1
    }

    fn block(&mut self, block: &[Stmt], behind: usize) -> usize {
        block.iter().rev().fold(behind, |behind, stmt| self.stmt(stmt, behind))
    }

    fn level(&self, levels_out: usize) -> &Level {
        &self.levels[self.levels.len() - 1 - levels_out]
    }

    /// The first step of a statement, or of whatever comes next if it has none.
    fn stmt(&mut self, Stmt { id, kind }: &Stmt, behind: usize) -> usize {
        match kind {
            Kind::Set(to, expr) => {
                let set = self.step(*id, Act::Set(*to), vec![behind]);
                self.reads(*id, expr, set)
            }
            Kind::Update(to, expr) => {
                let update = self.step(*id, Act::Update(*to), vec![behind]);
                self.reads(*id, expr, update)
            }
            Kind::Mention(v) => self.step(*id, Act::Mention(*v), vec![behind]),
            Kind::Log(v) => self.step(*id, Act::Read(*v), vec![behind]),
            Kind::If((v, _), yes, no) => {
                let next = [no, yes].map(|block| self.block(block, behind));
                self.step(*id, Act::Read(*v), next.to_vec())
            }
            Kind::Loop(body) => {
                let start = self.step(*id, Act::Nothing, vec![]);
                self.levels.push(Level { start, behind });
                let first = self.block(body, start);
                self.levels.pop();
                self.all[start].next.push(first);
                start
            }
            Kind::Block(body) => {
                self.levels.push(Level { start: behind, behind });
                let first = self.block(body, behind);
                self.levels.pop();
                first
            }
            Kind::Break(n) => self.level(*n).behind,
            Kind::Continue(n) => self.level(*n).start,
            Kind::Return(v) => self.step(*id, Act::Read(*v), vec![Steps::END]),
            Kind::Exit => self.step(*id, Act::Nothing, vec![]),
        }
    }

    fn reads(&mut self, id: u32, expr: &Expr, behind: usize) -> usize {
        match *expr {
            Expr::Constant(_) => behind,
            Expr::Variable(v) => self.step(id, Act::Read(v), vec![behind]),
            Expr::Sum(a, b) => {
                let second = self.step(id, Act::Read(b), vec![behind]);
                self.step(id, Act::Read(a), vec![second])
            }
        }
    }
}
