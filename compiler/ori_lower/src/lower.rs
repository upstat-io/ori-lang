//! Builds the graph of a function, step by step in the order in which it runs.

mod conditions;
mod numbers;

use ori_graph::{Exit, Flow, GraphRef, Left, Number, Op, Slot, Span as Place, Target, Type, TypeKind, Value};
use rustc_data_structures::fx::FxIndexSet;
use rustc_hir::def::Res;
use rustc_hir::{
    BindingMode, Block, Destination, Expr, ExprKind, HirId, HirIdMap, LetStmt, Pat, PatKind, QPath, StmtKind,
};
use rustc_middle::span_bug;
use rustc_middle::ty::{GenericArgsRef, Ty, TyCtxt, TypeckResults};
use rustc_span::Span;
use rustc_span::def_id::{DefId, LocalDefId};

use crate::assigned::{self, Assigned};
use crate::calls::{Call, called};
use crate::places::Places;
use crate::support::{Supported, Unsupported, look_through};
use crate::types::{Callees, Function, named, number, shape, symbol};

/// A function as a graph.
pub struct Lowered<'w> {
    /// What the linker calls the function.
    pub symbol: &'w str,
    pub graph: GraphRef<'w>,
    places: &'w FxIndexSet<Span>,
    /// The pattern that declares each variable of the graph.
    pub variables: &'w [HirId],
    /// The calls that the function can get to, in the order in which they run.
    pub calls: &'w [Call],
}

impl Lowered<'_> {
    /// The front end's name for a place in the graph's table.
    pub fn place(&self, place: Place) -> Span {
        self.places[place.index()]
    }
}

/// Builds the graphs of functions, one after another. Each lies in the memory of the one before.
#[derive(Default)]
pub struct Lowering<'tcx> {
    has_names: bool,
    callees: Callees<'tcx>,
    flow: Flow,
    places: Places,
    /// Where each variable is kept that has been declared so far.
    slots: HirIdMap<Slot>,
    variables: Vec<HirId>,
    exits: HirIdMap<Exits>,
    assigned: Assigned,
    calls: Vec<Call>,
}

impl<'tcx> Lowering<'tcx> {
    /// In a program with mistakes, what the linker calls a function can depend on one of them. Such a program gets
    /// graphs without names, which serve to find more mistakes.
    pub fn new(has_names: bool) -> Self {
        Lowering { has_names, ..Lowering::default() }
    }

    /// Builds the graph of a function, or fails with everything in it that is not supported. Other bodies than those of
    /// functions, such as the values of constants, are only looked through.
    pub fn lower<'w>(
        &'w mut self,
        tcx: TyCtxt<'tcx>,
        def: LocalDefId,
    ) -> Result<Option<Lowered<'w>>, Vec<Unsupported>> {
        self.restart();
        let supported = look_through(tcx, def, &mut self.callees, &mut self.assigned)?;
        let Some(Supported { function, body, types }) = supported else { return Ok(None) };
        let Lowering { has_names, callees, flow, places, slots, variables, exits, assigned, calls } = self;
        let has_names = *has_names;
        let mut lower =
            Lower { tcx, types, has_names, callees, flow, places, slots, variables, exits, assigned, calls };
        let mut parameters = vec![];
        for ty in function.parameters {
            let ty = lower.ty(*ty);
            parameters.push(lower.flow.builder.parameter(ty));
        }
        let state = lower.flow.builder.state_type();
        let state = lower.flow.builder.parameter(state);
        lower.flow.set(Flow::STATE, state);
        for (at, (parameter, value)) in body.params.iter().zip(parameters).enumerate() {
            lower.bind(parameter.pat, |flow, name, ty, is_mutable| {
                flow.declare_parameter(at as u32, name, ty, is_mutable, value)
            });
        }
        let ran = lower.give(body.value, Some(Flow::RESULT));
        let (symbol, result) = (lower.symbol(&function), lower.ty(function.result));
        let graph = self.flow.finish(ran, result);
        let Lowering { places, variables, calls, .. } = self;
        Ok(Some(Lowered { symbol, graph, places: &places.spans, variables, calls }))
    }

    /// Forgets the function before.
    fn restart(&mut self) {
        self.callees.restart();
        self.flow.restart();
        self.places.restart();
        self.slots.clear();
        self.variables.clear();
        self.exits.clear();
        self.assigned.restart();
        self.calls.clear();
    }
}

const SUPPORTED: &str = "a function is only lowered if everything in it is supported";

struct Lower<'w, 'tcx> {
    tcx: TyCtxt<'tcx>,
    types: &'tcx TypeckResults<'tcx>,
    has_names: bool,
    callees: &'w mut Callees<'tcx>,
    flow: &'w mut Flow,
    places: &'w mut Places,
    slots: &'w mut HirIdMap<Slot>,
    variables: &'w mut Vec<HirId>,
    /// The loops and labelled blocks, for the jumps out of them.
    exits: &'w mut HirIdMap<Exits>,
    assigned: &'w Assigned,
    calls: &'w mut Vec<Call>,
}

#[derive(Clone, Copy)]
struct Exits {
    target: Target,
    /// Where `break` puts its value.
    result: Option<Slot>,
}

impl<'tcx> Lower<'_, 'tcx> {
    /// Says which code the next nodes come from.
    fn at(&mut self, span: Span) {
        let place = self.places.place(self.tcx, &mut self.flow.builder, span);
        self.flow.builder.at(place);
    }

    fn ty(&mut self, ty: Ty<'tcx>) -> Type {
        if let Some(Number { kind, size }) = number(self.tcx, ty) {
            return self.flow.builder.ty(kind, size, "", &[]);
        }
        if let Some((id, args)) = named(self.tcx, ty) {
            return self.function(id, args).1;
        }
        let shape = shape(self.tcx, ty).expect(SUPPORTED);
        self.flow.builder.ty(shape.kind, shape.size, &shape.name(), &[])
    }

    /// What the linker calls a function, and its type, which nothing else has.
    fn function(&mut self, id: DefId, args: GenericArgsRef<'tcx>) -> (&'tcx str, Type) {
        let function = self.callees.find(self.tcx, id, args).expect(SUPPORTED);
        let mut parts = vec![];
        for ty in function.parameters.iter().chain([&function.result]) {
            parts.push(self.ty(*ty));
        }
        let symbol = self.symbol(&function);
        (symbol, self.flow.builder.ty(TypeKind::Function, 0, symbol, &parts))
    }

    fn symbol(&self, function: &Function<'tcx>) -> &'tcx str {
        if self.has_names { symbol(self.tcx, function.instance) } else { "" }
    }

    /// Runs an expression and gives its value.
    fn value(&mut self, e: &'tcx Expr<'tcx>) -> Result<Value, Left> {
        let given = self.expression(e)?;
        Ok(self.held(given))
    }

    fn held(&mut self, given: Option<Value>) -> Value {
        given.unwrap_or_else(|| {
            let unit = self.flow.builder.ty(TypeKind::Tuple, 0, "", &[]);
            self.flow.builder.value(Op::Tuple, &[], unit)
        })
    }

    /// Runs an expression and puts its value into a slot, if there is one. Where the value comes from several ways, each
    /// of them puts it there.
    fn give(&mut self, e: &'tcx Expr<'tcx>, to: Option<Slot>) -> Result<(), Left> {
        match e.kind {
            ExprKind::DropTemps(e) => self.give(e, to),
            // A conversion that changes nothing.
            ExprKind::Cast(from, _) if self.types.is_coercion_cast(from.hir_id) => self.give(from, to),
            ExprKind::If(condition, then, otherwise) => self.choice(e, condition, then, otherwise, to),
            ExprKind::Binary(op, left, right) if op.node.is_lazy() => self.lazy(e, op.node, left, right, to),
            ExprKind::Loop(block, ..) => self.repeat(e, block, to),
            ExprKind::Block(block, _) if block.targeted_by_break => self.labelled(e, block, to),
            ExprKind::Block(block, _) => self.block(e, block, to),
            _ => {
                let given = self.expression(e)?;
                self.put(e.span, given, to);
                Ok(())
            }
        }
    }

    /// Puts a value into a slot, if there is one. `span` is the place in the source that says so.
    fn put(&mut self, span: Span, given: Option<Value>, to: Option<Slot>) {
        let Some(slot) = to else { return };
        let value = self.held(given);
        if self.flow.is_variable(slot) {
            self.at(span);
            self.flow.init(slot, value);
        } else {
            self.flow.set(slot, value);
        }
    }

    /// A slot for what an expression gives, if that is more than `()`.
    fn result_slot(&mut self, e: &Expr<'tcx>) -> Option<Slot> {
        let ty = self.types.expr_ty(e);
        (!ty.is_unit() && !ty.is_never()).then(|| self.flow.slot())
    }

    /// What the ways that lead here have put into the slot.
    fn given(&self, result: Option<Slot>) -> Option<Value> {
        result.map(|slot| self.flow.get(slot).expect("every way that leads on from an expression gives its value"))
    }

    /// Runs an expression. `None` stands for `()`, which becomes a value only where something needs one.
    fn expression(&mut self, e: &'tcx Expr<'tcx>) -> Result<Option<Value>, Left> {
        let given = match e.kind {
            ExprKind::Lit(literal) => Some(self.literal(e, literal, false)),
            ExprKind::Unary(op, of) => Some(self.unary(e, op, of)?),
            ExprKind::Binary(op, left, right) if !op.node.is_lazy() => Some(self.binary(e, op.node, left, right)?),
            ExprKind::Cast(from, _) => Some(self.cast(e, from)?),
            ExprKind::Type(e, _) | ExprKind::DropTemps(e) => self.expression(e)?,
            ExprKind::Tup([]) => None,
            ExprKind::Path(ref path) => Some(self.path(e, path)),
            ExprKind::Block(block, _) if !block.targeted_by_break => {
                self.statements(block)?;
                block.expr.map_or(Ok(None), |e| self.expression(e))?
            }
            ExprKind::If(..) | ExprKind::Binary(..) | ExprKind::Loop(..) | ExprKind::Block(..) => {
                let result = self.result_slot(e);
                self.give(e, result)?;
                self.given(result)
            }
            ExprKind::Assign(to, value, _) => {
                let value = self.value(value)?;
                self.at(e.span);
                self.flow.assign(self.slot(to), value);
                None
            }
            ExprKind::AssignOp(op, to, by) => {
                // For numbers the right side runs first.
                let (to, by) = (self.slot(to), self.value(by)?);
                self.at(e.span);
                let held = self.flow.held(to);
                let value = self.operate(e, op.node.into(), held, by);
                self.flow.update(to, value);
                None
            }
            ExprKind::Break(to, value) => {
                let exits = self.exits(to);
                match value {
                    Some(value) => self.give(value, exits.result)?,
                    None => self.put(e.span, None, exits.result),
                }
                return Err(self.flow.jump(Exit::Out(exits.target)));
            }
            ExprKind::Continue(to) => return Err(self.flow.jump(Exit::Again(self.exits(to).target))),
            ExprKind::Ret(value) => {
                match value {
                    Some(value) => self.give(value, Some(Flow::RESULT))?,
                    None => self.put(e.span, None, Some(Flow::RESULT)),
                }
                return Err(self.flow.jump(Exit::Out(Flow::FUNCTION)));
            }
            ExprKind::Call(called, arguments) => {
                let function = self.value(called)?;
                Some(self.call(e, vec![function], arguments)?)
            }
            ExprKind::MethodCall(_, receiver, arguments, _) => {
                let (method, args) = called(self.tcx, self.types, e);
                let function = self.named_function(method, args);
                let receiver = self.value(receiver)?;
                Some(self.call(e, vec![function, receiver], arguments)?)
            }
            _ => span_bug!(e.span, "{SUPPORTED}, and this is not: {e:?}"),
        };
        if self.types.expr_ty(e).is_never() {
            // There is no value of this type, so the code never gets here.
            return Err(self.flow.jump(Exit::Never));
        }
        Ok(given)
    }

    fn slot(&self, place: &Expr<'tcx>) -> Slot {
        let variable = assigned::variable(place);
        self.slots[&variable.unwrap_or_else(|| span_bug!(place.span, "{SUPPORTED}, and this is no variable"))]
    }

    fn exits(&self, to: Destination) -> Exits {
        self.exits[&to.target_id.expect("the front end refuses jumps to nowhere")]
    }

    fn path(&mut self, e: &Expr<'tcx>, path: &QPath<'tcx>) -> Value {
        self.at(e.span);
        if let Res::Local(variable) = self.types.qpath_res(path, e.hir_id) {
            return self.flow.read(self.slots[&variable]);
        }
        let Some((id, args)) = named(self.tcx, self.types.expr_ty(e)) else {
            span_bug!(e.span, "{SUPPORTED}, and this is neither a variable nor a function")
        };
        self.named_function(id, args)
    }

    fn named_function(&mut self, id: DefId, args: GenericArgsRef<'tcx>) -> Value {
        let (symbol, ty) = self.function(id, args);
        self.flow.builder.context(symbol, ty)
    }

    fn call(&mut self, e: &Expr<'tcx>, mut inputs: Vec<Value>, more: &'tcx [Expr<'tcx>]) -> Result<Value, Left> {
        for argument in more {
            inputs.push(self.value(argument)?);
        }
        inputs.push(self.flow.state());
        self.at(e.span);
        let (named, args) = called(self.tcx, self.types, e);
        let function = self.callees.find(self.tcx, named, args).expect(SUPPORTED).instance.def_id();
        self.calls.push(Call { id: e.hir_id, function, stretch: self.flow.builder.last_stretch() });
        let result = self.ty(self.types.expr_ty(e));
        let state = self.flow.builder.state_type();
        let node = self.flow.builder.node(Op::Call, 0, &inputs, &[result, state]);
        let state = self.flow.builder.output(node, 1);
        self.flow.set(Flow::STATE, state);
        Ok(self.flow.builder.output(node, 0))
    }

    fn repeat(&mut self, e: &Expr<'tcx>, block: &'tcx Block<'tcx>, result: Option<Slot>) -> Result<(), Left> {
        // Variables that the loop declares itself are not known yet, and one from outside may not have a value yet.
        let known = self.assigned.in_loop(e.hir_id).filter_map(|variable| self.slots.get(&variable).copied());
        let changing: Vec<Slot> = known.filter(|slot| self.flow.get(*slot).is_some()).collect();
        self.at(e.span);
        let round = self.flow.begin_loop(&changing);
        self.exits.insert(e.hir_id, Exits { target: round.target(), result });
        let ran = self.block(e, block, None);
        self.flow.end_loop(round, ran)
    }

    fn labelled(&mut self, e: &Expr<'tcx>, block: &'tcx Block<'tcx>, result: Option<Slot>) -> Result<(), Left> {
        let whole = self.flow.begin_block();
        self.exits.insert(block.hir_id, Exits { target: whole.target(), result });
        let ran = self.block(e, block, result);
        self.flow.end_block(whole, ran)
    }

    fn block(&mut self, e: &Expr<'tcx>, block: &'tcx Block<'tcx>, result: Option<Slot>) -> Result<(), Left> {
        self.statements(block)?;
        match block.expr {
            Some(last) => self.give(last, result)?,
            None => self.put(e.span, None, result),
        }
        Ok(())
    }

    fn statements(&mut self, block: &'tcx Block<'tcx>) -> Result<(), Left> {
        for statement in block.stmts {
            match statement.kind {
                StmtKind::Let(declared) => self.declare(declared)?,
                // It is compiled by itself.
                StmtKind::Item(_) => {}
                StmtKind::Expr(e) | StmtKind::Semi(e) => {
                    self.expression(e)?;
                }
            }
        }
        Ok(())
    }

    fn declare(&mut self, declared: &'tcx LetStmt<'tcx>) -> Result<(), Left> {
        let variable = self.bind(declared.pat, Flow::declare);
        let Some(value) = declared.init else { return Ok(()) };
        if variable.is_none()
            && let Some(named) = assigned::variable(value)
        {
            // `let _ = x;` does not look at `x`.
            self.at(value.span);
            self.flow.mention(self.slots[&named]);
            return Ok(());
        }
        self.give(value, variable)
    }

    /// Declares the variable that a pattern names, if it does. `declare` gets its name, its type and whether it is `mut`.
    fn bind(&mut self, pattern: &Pat<'tcx>, declare: impl FnOnce(&mut Flow, &str, Type, bool) -> Slot) -> Option<Slot> {
        let PatKind::Binding(_, id, name, None) = pattern.kind else { return None };
        let BindingMode(_, mutability) = self.types.extract_binding_mode(self.tcx.sess, pattern.hir_id, pattern.span);
        let ty = self.ty(self.types.node_type(pattern.hir_id));
        self.at(pattern.span);
        let slot = declare(self.flow, name.as_str(), ty, mutability.is_mut());
        self.slots.insert(id, slot);
        self.variables.push(id);
        Some(slot)
    }
}
