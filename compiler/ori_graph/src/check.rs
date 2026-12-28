//! Checks that a graph keeps the rules of an RVSDG. Every pass can rely on them afterwards.

use std::fmt;

use crate::graph::{Def, GraphRef, Node, Region, Type, Value};
use crate::op::Fits;
use crate::order::{Order, Places};
use crate::{Op, TypeKind};

/// The rule that a graph breaks, and where.
#[derive(Debug, PartialEq, Eq)]
pub struct Broken(pub String);

impl fmt::Display for Broken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Broken {}

macro_rules! ensure {
    ($rule:expr, $($message:tt)*) => {
        if !$rule {
            return Err(Broken(format!($($message)*)));
        }
    };
}

/// Checks a whole graph.
///
/// @contract check.whole implements
pub fn check(graph: &GraphRef) -> Result<(), Broken> {
    Checker::default().check(graph)
}

/// Checks one graph after another, and keeps the memory that this takes.
#[derive(Default)]
pub struct Checker {
    order: Order,
    /// By value: where it can be used.
    seen: Vec<Places>,
}

impl Checker {
    /// Checks a whole graph. It may come from anywhere, so no number in it is trusted before it has been looked at.
    ///
    /// @contract check.in_order implements
    pub fn check(&mut self, g: &GraphRef) -> Result<(), Broken> {
        g.rows().map_err(Broken)?;
        belong(g)?;
        signature(g)?;
        self.find_seen(g);
        for region in g.regions() {
            self.can_see(g, self.order.end(region), g.results(region), || format!("{region:?} gives"))?;
        }
        for node in g.nodes() {
            self.can_see(g, self.order.node(node), g.inputs(node), || {
                format!("{node:?} in {:?} uses", g.node_region[node.index()])
            })?;
            operation(g, node)?;
        }
        for (stretch, region) in g.stretch_region.iter().enumerate() {
            let end = self.order.end(*region);
            for at in g.events_in(stretch as u32) {
                let value = g.event_value[at as usize];
                ensure!(
                    value.is_none() || self.seen[value.index()].contains(end),
                    "a variable holds {value:?} in {region:?}, and only {:?} knows it",
                    g.home(value)
                );
            }
        }
        ensure!(std::str::from_utf8(g.text).is_ok(), "the texts are not valid UTF-8");
        Ok(())
    }

    /// Finds out where each value can be used. Values are the arguments of all regions, then the outputs of all nodes.
    fn find_seen(&mut self, g: &GraphRef) {
        let Checker { order, seen } = self;
        order.find(g);
        let (arguments, outputs) = g.value_def.split_at(g.node_outputs[0] as usize);
        seen.clear();
        seen.extend(arguments.iter().map(|region| order.places(Region(*region))));
        seen.extend(outputs.iter().map(|node| order.places_after(g, Node(*node))));
    }

    /// What is used at a place was made before it, in a region around it. `who` begins the message about anything else.
    ///
    /// @contract check.in_order implements
    #[inline]
    fn can_see(&self, g: &GraphRef, place: u32, values: &[Value], who: impl Fn() -> String) -> Result<(), Broken> {
        let Some(value) = values.iter().find(|value| !self.seen[value.index()].contains(place)) else { return Ok(()) };
        let (who, home) = (who(), g.home(*value));
        Err(Broken(match g.def(*value) {
            Def::Output(maker, _) if self.order.places(home).contains(place) => {
                format!("{who} {value:?}, which {maker:?} only makes later")
            }
            _ => format!("{who} {value:?} from {home:?}, which does not lie around it"),
        }))
    }
}

/// Nodes, regions and values are numbered as they lie in each other, and each knows to what it belongs.
fn belong(g: &GraphRef) -> Result<(), Broken> {
    ensure!(!g.region_node.is_empty(), "the function has no region");
    let mut before = g.region_node[0];
    ensure!(before.is_none(), "the function's own region belongs to a node");
    ensure!(g.region_node[1..].is_sorted(), "the regions are not in breadth-first order");
    for region in g.regions().skip(1) {
        let owner = g.region_node[region.index()];
        ensure!(!owner.is_none(), "{region:?} belongs to no node");
        let is_held = owner == before || g.op(owner).is_structural() && g.node_arg[owner.index()] == region.0;
        ensure!(is_held, "{owner:?} does not hold {region:?}");
        ensure!(g.node_region[owner.index()] < region, "{region:?} comes before the node it belongs to");
        before = owner;
    }
    for node in g.nodes().filter(|node| g.op(*node).is_structural()) {
        let first = g.region_node.get(g.node_arg[node.index()] as usize);
        ensure!(first == Some(&node), "{node:?} is a {} and has no region", g.op(node).name());
    }
    if let Some((node, region)) = stray(g.region_nodes, |node| g.node_region[node].0) {
        return Err(Broken(format!("n{node} does not know that it lies in r{region}")));
    }
    if let Some((argument, region)) = stray(g.region_args, |value| g.value_def[value]) {
        return Err(Broken(format!("v{argument} does not know that it belongs to r{region}")));
    }
    if let Some((output, node)) = stray(g.node_outputs, |value| g.value_def[value]) {
        return Err(Broken(format!("v{output} does not know that n{node} makes it")));
    }
    Ok(())
}

/// The first row that names another owner than the one to which it belongs, and that one. `starts` says where the rows of
/// each owner begin.
fn stray(starts: &[u32], owner: impl Fn(usize) -> u32) -> Option<(usize, usize)> {
    starts.windows(2).enumerate().find_map(|(own, rows)| {
        let stray = (rows[0] as usize..rows[1] as usize).find(|row| owner(*row) as usize != own)?;
        Some((stray, own))
    })
}

/// The function's own region takes what it refers to, its parameters and the state, and gives a result and the state.
///
/// @contract check.whole implements
fn signature(g: &GraphRef) -> Result<(), Broken> {
    let is_state = |value: Value| g.kind_of(value) == TypeKind::State;
    let mut parameters = g.args(GraphRef::ROOT).skip(g.context.len());
    let first = parameters.position(is_state);
    ensure!(first.is_some(), "the function has no state");
    ensure!(parameters.next().is_none(), "the function must take the state last");
    let results = g.results(GraphRef::ROOT);
    ensure!(
        matches!(results, [result, state] if !is_state(*result) && is_state(*state)),
        "the function must give a result and the state, and it gives {results:?}"
    );
    Ok(())
}

fn types(g: &GraphRef, values: &[Value]) -> impl Iterator<Item = Type> {
    values.iter().map(|value| g.type_of(*value))
}

/// The types of what a node gives.
fn outputs(g: &GraphRef, node: Node) -> impl Iterator<Item = Type> {
    g.outputs(node).map(|value| g.type_of(value))
}

/// The types of what a region takes.
fn arguments(g: &GraphRef, region: Region) -> impl Iterator<Item = Type> {
    g.args(region).map(|value| g.type_of(value))
}

/// @contract check.shape implements
fn choice(g: &GraphRef, node: Node) -> Result<(), Broken> {
    let [selector] = g.inputs(node) else {
        return Err(Broken(format!("the choice {node:?} does not have exactly one value to choose by")));
    };
    let kind = g.kind_of(*selector);
    ensure!(
        matches!(kind, TypeKind::Bool | TypeKind::Uint | TypeKind::Way),
        "the choice {node:?} is made by a value of kind {kind:?}"
    );
    ensure!(g.regions_of(node).len() >= 2, "the choice {node:?} has fewer than two regions");
    ensure!(
        kind != TypeKind::Bool || g.regions_of(node).len() == 2,
        "the choice {node:?} is made by a bool and needs two regions"
    );
    for region in g.regions_of(node) {
        ensure!(g.args(region).len() == 0, "{region:?} belongs to the choice {node:?} and has arguments");
        ensure!(
            types(g, g.results(region)).eq(outputs(g, node)),
            "the results of {region:?} do not fit the outputs of {node:?}"
        );
    }
    Ok(())
}

/// @contract check.shape implements
fn body(g: &GraphRef, node: Node) -> Result<(), Broken> {
    ensure!(g.regions_of(node).len() == 1, "the loop {node:?} does not have exactly one region");
    let region = g.body(node);
    let [again, next @ ..] = g.results(region) else {
        return Err(Broken(format!("the loop {node:?} does not say whether to go round again")));
    };
    ensure!(g.kind_of(*again) == TypeKind::Bool, "the loop {node:?} does not end on a bool");
    let entering = || types(g, g.inputs(node));
    ensure!(arguments(g, region).eq(entering()), "the arguments of {region:?} do not fit the inputs of {node:?}");
    ensure!(types(g, next).eq(entering()), "the results of {region:?} do not fit the inputs of {node:?}");
    ensure!(outputs(g, node).eq(entering()), "the outputs of {node:?} do not fit its inputs");
    Ok(())
}

/// The node takes and gives what its operation needs.
///
/// @contract check.shape implements
fn operation(g: &GraphRef, node: Node) -> Result<(), Broken> {
    let (op, inputs) = (g.op(node), g.inputs(node));
    let fits = match op.signature() {
        Some((takes, gives)) => {
            let first = inputs.first().map_or(Type::NONE, |input| g.type_of(*input));
            let fit = |value: Value, wanted: &Fits| match wanted {
                Fits::Same => g.type_of(value) == first,
                Fits::Any(kinds) => kinds.contains(g.kind_of(value)),
            };
            let outputs = g.outputs(node);
            inputs.len() == takes.len()
                && outputs.len() == gives.len()
                && inputs.iter().zip(takes).all(|(input, wanted)| fit(*input, wanted))
                && outputs.zip(gives).all(|(output, wanted)| fit(output, wanted))
                && match op {
                    Op::Const => constant(g, node),
                    Op::Shl | Op::Shr => g.size_of(inputs[1]) == 4,
                    _ => true,
                }
        }
        None => match op {
            Op::Gamma => return choice(g, node),
            Op::Theta => return body(g, node),
            Op::Tuple => is_tuple(g, node),
            Op::Call => return call(g, node),
            _ => unreachable!("{op:?} has a signature"),
        },
    };
    ensure!(fits, "{node:?} is a {} whose inputs and outputs do not fit it", op.name());
    Ok(())
}

fn constant(g: &GraphRef, node: Node) -> bool {
    (g.node_arg[node.index()] as usize) < g.const_bits.len() && g.outputs(node).all(|value| g.size_of(value) <= 8)
}

fn is_tuple(g: &GraphRef, node: Node) -> bool {
    let mut outputs = outputs(g, node);
    let ty = outputs.next().filter(|ty| g.kind(*ty) == TypeKind::Tuple);
    outputs.next().is_none() && ty.is_some_and(|ty| types(g, g.inputs(node)).eq(g.parts(ty).iter().copied()))
}

/// The last input and the last output are the state, the first input is the function.
fn call(g: &GraphRef, node: Node) -> Result<(), Broken> {
    let is = |value: &Value, kind: TypeKind| g.kind_of(*value) == kind;
    let fits = match g.inputs(node) {
        [function, arguments @ .., before] if is(function, TypeKind::Function) => {
            let Some((gives, takes)) = g.parts(g.type_of(*function)).split_last() else {
                return Err(Broken(format!("the function that {node:?} calls has no result type")));
            };
            let mut outputs = g.outputs(node);
            let (result, after) = (outputs.next(), outputs.next());
            types(g, arguments).eq(takes.iter().copied())
                && result.is_some_and(|result| g.type_of(result) == *gives)
                && is(before, TypeKind::State)
                && after.is_some_and(|after| is(&after, TypeKind::State))
                && outputs.next().is_none()
        }
        _ => false,
    };
    ensure!(fits, "{node:?} is a call whose inputs and outputs do not fit it");
    Ok(())
}
