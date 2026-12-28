//! Runs a program step by step.

use crate::program::{Expr, Kind, Program, Stmt, VARIABLES};

/// How a run ended: with a result, by leaving the program, or not within the steps allowed.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Result(u8),
    Exit,
    Endless,
}

/// Runs a program whose variables all have a value at the start. Returns how it ended and what it logged.
pub fn walk(program: &Program, held: [u8; VARIABLES], steps: u32) -> (Outcome, Vec<u8>) {
    let mut walk = Walk { held, log: vec![], steps };
    let outcome = match walk.run(&program.body) {
        Step::Stop(outcome) => outcome,
        Step::Next => Outcome::Result(walk.held[0]),
        Step::Break(_) | Step::Continue(_) => unreachable!("every jump has a target"),
    };
    (outcome, walk.log)
}

enum Step {
    Next,
    Break(usize),
    Continue(usize),
    Stop(Outcome),
}

struct Walk {
    held: [u8; VARIABLES],
    log: Vec<u8>,
    steps: u32,
}

impl Walk {
    fn step(&mut self) -> Step {
        match self.steps.checked_sub(1) {
            Some(left) => {
                self.steps = left;
                Step::Next
            }
            None => Step::Stop(Outcome::Endless),
        }
    }

    fn run(&mut self, block: &[Stmt]) -> Step {
        for stmt in block {
            let step = match self.step() {
                Step::Next => self.stmt(&stmt.kind),
                stop => stop,
            };
            if !matches!(step, Step::Next) {
                return step;
            }
        }
        Step::Next
    }

    fn value(&self, expr: &Expr) -> u8 {
        match *expr {
            Expr::Variable(v) => self.held[v],
            Expr::Constant(c) => c,
            Expr::Sum(a, b) => self.held[a].wrapping_add(self.held[b]),
        }
    }

    fn stmt(&mut self, kind: &Kind) -> Step {
        match kind {
            Kind::Set(to, expr) => {
                self.held[*to] = self.value(expr);
                Step::Next
            }
            Kind::Update(to, expr) => {
                self.held[*to] = self.held[*to].wrapping_add(self.value(expr));
                Step::Next
            }
            Kind::Mention(_) => Step::Next,
            Kind::Log(v) => {
                self.log.push(self.held[*v]);
                Step::Next
            }
            Kind::If((v, c), yes, no) => self.run(if self.held[*v] < *c { yes } else { no }),
            Kind::Loop(body) => loop {
                match self.step() {
                    Step::Next => {}
                    stop => break stop,
                }
                match self.run(body) {
                    Step::Next | Step::Continue(0) => {}
                    Step::Break(0) => break Step::Next,
                    Step::Break(n) => break Step::Break(n - 1),
                    Step::Continue(n) => break Step::Continue(n - 1),
                    stop => break stop,
                }
            },
            Kind::Block(body) => match self.run(body) {
                Step::Break(0) => Step::Next,
                Step::Break(n) => Step::Break(n - 1),
                Step::Continue(n) => Step::Continue(n - 1),
                other => other,
            },
            Kind::Break(n) => Step::Break(*n),
            Kind::Continue(n) => Step::Continue(*n),
            Kind::Return(v) => Step::Stop(Outcome::Result(self.held[*v])),
            Kind::Exit => Step::Stop(Outcome::Exit),
        }
    }
}
