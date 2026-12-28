//! The graph of a function, written down for others to draw.

use std::path::Path;

use anyhow::{Context, Result, anyhow};
use ori_graph::{File, GraphRef, Node, Span, TypeKind, Value};
use serde::Serialize;

/// A function as ori keeps it. The numbers are those of ori's own graph: regions, nodes and values are counted from 0.
#[derive(Serialize)]
pub struct Graph {
    regions: Vec<DrawnRegion>,
    nodes: Vec<DrawnNode>,
    values: Vec<DrawnValue>,
}

#[derive(Serialize)]
struct DrawnRegion {
    args: Vec<u32>,
    nodes: Vec<u32>,
    results: Vec<u32>,
}

#[derive(Serialize)]
struct DrawnNode {
    op: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    constant: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    inputs: Vec<u32>,
    outputs: Vec<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    regions: Vec<u32>,
    /// The first byte of the source that it stands for, and the one behind the last.
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<(usize, usize)>,
}

#[derive(Serialize)]
struct DrawnValue {
    #[serde(rename = "type")]
    ty: String,
    /// The variables that hold it, in the order in which they get it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    names: Vec<String>,
}

/// One function out of a graph file.
pub struct Function {
    pub symbol: String,
    pub graph: Graph,
}

impl Function {
    /// Reads the function with this path. Places in the source are counted from `begins`, its first byte.
    pub fn read(file: &Path, path: &str, begins: usize) -> Result<Function> {
        let opened =
            File::open(file).map_err(|e| anyhow!("{e}")).with_context(|| format!("cannot open {}", file.display()))?;
        let module = opened.view();
        let at = (0..module.len()).find(|at| module.item(*at).path == path);
        let at = at.with_context(|| format!("{} holds no function {path}", file.display()))?;
        Ok(Function { symbol: module.item(at).symbol.to_string(), graph: Graph::of(&module.graph(at), begins) })
    }
}

impl Graph {
    fn of(graph: &GraphRef, begins: usize) -> Graph {
        let regions = graph.regions().map(|region| DrawnRegion {
            args: numbers(graph.args(region)),
            nodes: graph.nodes_in(region).map(|node| node.0).collect(),
            results: numbers(graph.results(region).iter().copied()),
        });
        let nodes = graph.nodes().map(|node| DrawnNode {
            op: graph.op(node).name(),
            constant: constant(graph, node),
            inputs: numbers(graph.inputs(node).iter().copied()),
            outputs: numbers(graph.outputs(node)),
            regions: graph.regions_of(node).map(|region| region.0).collect(),
            source: place(graph, graph.node_span[node.index()], begins),
        });
        let values = graph
            .values()
            .map(|value| DrawnValue { ty: graph.type_name(graph.type_of(value)), names: names(graph, value) });
        Graph { regions: regions.collect(), nodes: nodes.collect(), values: values.collect() }
    }
}

fn numbers(values: impl Iterator<Item = Value>) -> Vec<u32> {
    values.map(|value| value.0).collect()
}

/// A constant as it would stand in the source.
fn constant(graph: &GraphRef, node: Node) -> Option<String> {
    let bits = graph.constant(node)?;
    let value = graph.output(node, 0);
    Some(match graph.kind_of(value) {
        TypeKind::Bool => (bits != 0).to_string(),
        TypeKind::Char => {
            u32::try_from(bits).ok().and_then(char::from_u32).map_or_else(|| bits.to_string(), |c| format!("{c:?}"))
        }
        TypeKind::Int => {
            let unused = 64 - 8 * graph.size_of(value);
            ((bits << unused).cast_signed() >> unused).to_string()
        }
        _ => bits.to_string(),
    })
}

fn names(graph: &GraphRef, value: Value) -> Vec<String> {
    let mut names: Vec<String> = vec![];
    for event in graph.events().filter(|event| event.value == value) {
        let name = graph.text_of(graph.local_name[event.local as usize]);
        if !names.iter().any(|known| known == name) {
            names.push(name.to_string());
        }
    }
    names
}

/// Where a node comes from. What a macro wrote comes from where the macro was used.
fn place(graph: &GraphRef, mut span: Span, begins: usize) -> Option<(usize, usize)> {
    while !span.is_none() && !graph.span_origin[span.index()].is_none() {
        span = graph.span_origin[span.index()];
    }
    if span.is_none() {
        return None;
    }
    let bounds = [graph.span_lo[span.index()], graph.span_hi[span.index()]].map(|at| (at as usize).checked_sub(begins));
    Some((bounds[0]?, bounds[1]?))
}
