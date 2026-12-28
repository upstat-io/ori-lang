//! Makes the graph of a program, as the compiler does it for Rust code.

use ori_graph::{Exit, Flow, Graph, Left, Op, Slot, Span, Target, Type, TypeKind, Value};

use crate::program::{Expr, Kind, Program, Stmt, VARIABLES};

/// The graph of a program. Each node knows the number of the statement it comes from, as its place in the file.
pub fn to_graph(program: &Program) -> Graph {
    let mut flow = Flow::new();
    let byte = flow.builder.ty(TypeKind::Uint, 1, "", &[]);
    let variables: Vec<Slot> = (0..VARIABLES)
        .map(|at| {
            let (name, is_mutable) = (format!("v{at}"), program.mutable[at]);
            if at < program.parameters {
                let value = flow.builder.parameter(byte);
                flow.declare_parameter(at as u32, &name, byte, is_mutable, value)
            } else {
                flow.declare(&name, byte, is_mutable)
            }
        })
        .collect();
    let state = flow.builder.state_type();
    let state = flow.builder.parameter(state);
    flow.set(Flow::STATE, state);

    let mut make = Make { flow, variables, targets: vec![], byte };
    let result = make.block(&program.body).map(|()| {
        make.place(0);
        let value = make.flow.read(make.variables[0]);
        make.flow.set(Flow::RESULT, value);
    });
    make.flow.finish(result, byte).to_owned()
}

struct Make {
    flow: Flow,
    variables: Vec<Slot>,
    targets: Vec<Target>,
    byte: Type,
}

impl Make {
    fn place(&mut self, id: u32) {
        let file = self.flow.builder.text("program");
        let span = self.flow.builder.span(file, id, id, Span::NONE);
        self.flow.builder.at(span);
    }

    fn read(&mut self, variable: usize) -> Value {
        self.flow.read(self.variables[variable])
    }

    fn value(&mut self, expr: &Expr) -> Value {
        match *expr {
            Expr::Variable(v) => self.read(v),
            Expr::Constant(c) => self.flow.builder.constant(self.byte, c.into()),
            Expr::Sum(a, b) => {
                let inputs = [self.read(a), self.read(b)];
                self.flow.builder.value(Op::Add, &inputs, self.byte)
            }
        }
    }

    fn call(&mut self, symbol: &str, arguments: &[Value]) {
        let unit = self.flow.builder.ty(TypeKind::Tuple, 0, "", &[]);
        let state = self.flow.builder.state_type();
        let parts: Vec<Type> = arguments.iter().map(|_| self.byte).chain([unit]).collect();
        let ty = self.flow.builder.ty(TypeKind::Function, 0, symbol, &parts);
        let function = self.flow.builder.context(symbol, ty);
        let inputs = [&[function], arguments, &[self.flow.state()]].concat();
        let node = self.flow.builder.node(Op::Call, 0, &inputs, &[unit, state]);
        let state = self.flow.builder.output(node, 1);
        self.flow.set(Flow::STATE, state);
    }

    fn block(&mut self, block: &[Stmt]) -> Result<(), Left> {
        block.iter().try_for_each(|stmt| {
            self.place(stmt.id);
            self.stmt(&stmt.kind)
        })
    }

    fn target(&self, levels_out: usize) -> Target {
        self.targets[self.targets.len() - 1 - levels_out]
    }

    fn nested(&mut self, body: &[Stmt], target: Target) -> Result<(), Left> {
        self.targets.push(target);
        let result = self.block(body);
        self.targets.pop();
        result
    }

    fn stmt(&mut self, kind: &Kind) -> Result<(), Left> {
        match kind {
            Kind::Set(to, expr) => {
                let value = self.value(expr);
                self.flow.assign(self.variables[*to], value);
                Ok(())
            }
            Kind::Update(to, expr) => {
                let (to, by) = (self.variables[*to], self.value(expr));
                let inputs = [self.flow.held(to), by];
                let value = self.flow.builder.value(Op::Add, &inputs, self.byte);
                self.flow.update(to, value);
                Ok(())
            }
            Kind::Mention(v) => {
                self.flow.mention(self.variables[*v]);
                Ok(())
            }
            Kind::Log(v) => {
                let value = self.read(*v);
                self.call("log", &[value]);
                Ok(())
            }
            Kind::If((v, c), yes, no) => {
                let bound = self.flow.builder.constant(self.byte, (*c).into());
                let boolean = self.flow.builder.bool_type();
                let held = self.read(*v);
                let test = self.flow.builder.value(Op::Lt, &[held, bound], boolean);
                let fork = self.flow.fork(test, 2);
                for (region, body) in [(1, yes), (0, no)] {
                    self.flow.enter(&fork, region);
                    let result = self.block(body);
                    self.flow.leave(&fork, result);
                }
                self.flow.join(fork)
            }
            Kind::Loop(body) => {
                let held = self.variables.iter().copied().filter(|variable| self.flow.get(*variable).is_some());
                let held: Vec<Slot> = held.collect();
                let round = self.flow.begin_loop(&held);
                let result = self.nested(body, round.target());
                self.flow.end_loop(round, result)
            }
            Kind::Block(body) => {
                let block = self.flow.begin_block();
                let result = self.nested(body, block.target());
                self.flow.end_block(block, result)
            }
            Kind::Break(n) => Err(self.flow.jump(Exit::Out(self.target(*n)))),
            Kind::Continue(n) => Err(self.flow.jump(Exit::Again(self.target(*n)))),
            Kind::Return(v) => {
                let value = self.read(*v);
                self.flow.set(Flow::RESULT, value);
                Err(self.flow.jump(Exit::Out(Flow::FUNCTION)))
            }
            Kind::Exit => {
                self.call("exit", &[]);
                Err(self.flow.jump(Exit::Never))
            }
        }
    }
}
