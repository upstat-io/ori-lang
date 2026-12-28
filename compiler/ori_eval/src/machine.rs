//! Runs whole functions.

use std::collections::HashMap;
use std::fmt;

use ori_graph::{GraphRef, Node, Op, Region, Value};

use crate::compute::compute;

/// Everything a program can reach outside of itself.
///
/// @contract run.world implements
pub trait World {
    /// Calls a function that the program does not contain. `None` if there is no such function.
    fn call(&mut self, symbol: &str, arguments: &[u64]) -> Option<u64>;
}

/// Why a run ended without a result.
///
/// @contract run.trouble implements
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Trouble {
    /// The program ended itself.
    Abort,
    /// An operation got a value that is not defined, or is not defined for the values it got.
    Undefined(Node),
    /// Nobody knows this function.
    Unknown(String),
    /// It has run for as long as it was allowed to.
    Steps,
    /// Its calls are nested as deeply as they are allowed to be.
    Depth,
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Trouble::Abort => f.write_str("the program ended itself"),
            Trouble::Undefined(node) => write!(f, "{node:?} got a value it is not defined for"),
            Trouble::Unknown(symbol) => write!(f, "there is no function {symbol}"),
            Trouble::Steps => f.write_str("it has run for as long as it was allowed to"),
            Trouble::Depth => f.write_str("its calls are nested too deeply"),
        }
    }
}

impl std::error::Error for Trouble {}

/// Runs the functions of a program.
pub struct Machine<'m, W> {
    functions: HashMap<&'m str, GraphRef<'m>>,
    pub world: W,
    /// How many nodes may still run.
    pub steps: u64,
    /// How many more calls may be nested.
    pub depth: u32,
}

/// What each value of a function holds, if it is defined.
type Held = [Option<u64>];

impl<'m, W: World> Machine<'m, W> {
    pub fn new(functions: impl IntoIterator<Item = (&'m str, GraphRef<'m>)>, world: W, steps: u64) -> Self {
        Machine { functions: functions.into_iter().collect(), world, steps, depth: 1000 }
    }

    /// @contract run.call implements
    pub fn call(&mut self, symbol: &str, arguments: &[u64]) -> Result<Option<u64>, Trouble> {
        let Some(graph) = self.functions.get(symbol).copied() else {
            let result = self.world.call(symbol, arguments);
            return result.map(Some).ok_or_else(|| Trouble::Unknown(symbol.into()));
        };
        self.depth = self.depth.checked_sub(1).ok_or(Trouble::Depth)?;
        let mut held = vec![None; graph.value_type.len()];
        // What the function refers to and the state have no bits of their own.
        let referred = graph.context.iter().map(|_| 0);
        for (parameter, bits) in graph.args(GraphRef::ROOT).zip(referred.chain(arguments.iter().copied()).chain([0])) {
            held[parameter.index()] = Some(bits);
        }
        self.region(&graph, GraphRef::ROOT, &mut held)?;
        self.depth += 1;
        Ok(held[graph.results(GraphRef::ROOT)[0].index()])
    }

    /// @contract run.region implements
    fn region(&mut self, g: &GraphRef, region: Region, held: &mut Held) -> Result<(), Trouble> {
        g.nodes_in(region).try_for_each(|node| self.node(g, node, held))
    }

    /// @contract run.region implements
    /// @contract run.operation implements
    fn node(&mut self, g: &GraphRef, node: Node, held: &mut Held) -> Result<(), Trouble> {
        self.steps = self.steps.checked_sub(1).ok_or(Trouble::Steps)?;
        let defined = |value: Value, held: &Held| held[value.index()].ok_or(Trouble::Undefined(node));
        let inputs = g.inputs(node);
        match g.op(node) {
            Op::Gamma => {
                let taken = defined(inputs[0], held)? as usize;
                let region = g.regions_of(node).nth(taken).ok_or(Trouble::Undefined(node))?;
                self.region(g, region, held)?;
                pass(held, g.results(region), g.outputs(node));
            }
            Op::Theta => {
                let region = g.regions_of(node).next().ok_or(Trouble::Undefined(node))?;
                let (again, next) = g.results(region).split_first().ok_or(Trouble::Undefined(node))?;
                pass(held, inputs, g.args(region));
                loop {
                    self.steps = self.steps.checked_sub(1).ok_or(Trouble::Steps)?;
                    self.region(g, region, held)?;
                    if defined(*again, held)? == 0 {
                        break;
                    }
                    pass(held, next, g.args(region));
                }
                pass(held, next, g.outputs(node));
            }
            Op::Undef => held[g.output(node, 0).index()] = None,
            Op::Const => held[g.output(node, 0).index()] = g.constant(node),
            Op::Tuple => held[g.output(node, 0).index()] = Some(0),
            Op::Abort => return Err(Trouble::Abort),
            Op::Call => {
                let (function, rest) = inputs.split_first().ok_or(Trouble::Undefined(node))?;
                let arguments: Result<Vec<u64>, Trouble> =
                    rest[..rest.len() - 1].iter().map(|v| defined(*v, held)).collect();
                let symbol = g.text_of(g.type_name[g.type_of(*function).index()]);
                held[g.output(node, 0).index()] = self.call(symbol, &arguments?)?;
                held[g.output(node, 1).index()] = Some(0);
            }
            op => {
                let bits: Result<Vec<u64>, Trouble> = inputs.iter().map(|v| defined(*v, held)).collect();
                let outputs = compute(op, g.number(inputs[0]), g.number(g.output(node, 0)), &bits?);
                let outputs = outputs.ok_or(Trouble::Undefined(node))?;
                for (output, bits) in g.outputs(node).zip(outputs) {
                    held[output.index()] = Some(bits);
                }
            }
        }
        Ok(())
    }
}

/// Hands values on, all at once.
///
/// @contract run.pass implements
fn pass(held: &mut Held, from: &[Value], to: impl Iterator<Item = Value>) {
    let bits: Vec<Option<u64>> = from.iter().map(|v| held[v.index()]).collect();
    for (to, bits) in to.zip(bits) {
        held[to.index()] = bits;
    }
}
