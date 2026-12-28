//! Removes everything that no result depends on: operations, whole choices and loops, and single arguments and outputs of
//! those that stay.
//!
//! In most functions there is nothing to remove. So a quick look comes first, and only if that finds something that nobody
//! uses does the pass find out what follows from it.

use ori_graph::{Def, Graph, GraphRef, Kept, Node, Op, Region, Table, Value};

use crate::Run;

#[derive(Default)]
pub struct Prune {
    /// By value: whether anything uses it, needed or not.
    used: Vec<bool>,
    live: Live,
    kept: Kept<Table>,
}

impl Run for Prune {
    /// @contract prune.function implements
    fn run<'g>(&mut self, old: &GraphRef<'g>, new: &'g mut Graph) -> GraphRef<'g> {
        if self.is_all_needed(old) {
            return *old;
        }
        self.live.find(old);
        let stays = Stays { g: old, live: &self.live.marks };
        if old.values().all(|value| stays.value(value)) && old.nodes().all(|node| stays.node(node)) {
            return *old;
        }
        stays.note(&mut self.kept);
        old.keep(&self.kept, new)
    }
}

impl Prune {
    /// Whether everything is needed, as far as a quick look tells.
    ///
    /// It asks that something uses each value, or at least another output of the same operation. From use to use the way
    /// then leads on and outwards until it comes to what the function gives. It can only end before that in a variable of a
    /// loop that nothing uses after the loop. Such a variable is needed if it has a say in how often the loop runs, or in
    /// one that is used after it.
    fn is_all_needed(&mut self, g: &GraphRef) -> bool {
        self.used.clear();
        self.used.resize(g.value_type.len(), false);
        for values in [g.input, g.result] {
            values.iter().for_each(|value| self.used[value.index()] = true);
        }
        let is_used = |value: Value| self.used[value.index()];
        g.args(GraphRef::ROOT).take(g.context.len()).all(is_used)
            && g.nodes().all(|node| {
                let mut outputs = g.outputs(node);
                match g.op(node) {
                    Op::Gamma => outputs.len() > 0 && outputs.all(is_used),
                    Op::Theta => outputs.any(is_used) && self.live.is_all_needed_in_loop(g, node, is_used),
                    _ => outputs.any(is_used),
                }
            })
    }
}

/// Follows what something depends on. Values that only exist together, such as the four that make up a loop variable, are
/// marked together.
#[derive(Default)]
struct Live {
    /// By value.
    marks: Vec<bool>,
    /// Marked values whose needs have not been looked at yet.
    open: Vec<Value>,
}

impl Live {
    /// Marks everything that a function needs.
    ///
    /// @contract prune.live implements
    fn find(&mut self, g: &GraphRef) {
        self.begin(g);
        g.results(GraphRef::ROOT).iter().for_each(|result| self.mark(*result));
        g.args(GraphRef::ROOT).skip(g.context.len()).for_each(|parameter| self.mark(parameter));
        while let Some(value) = self.open.pop() {
            self.needs(g, value);
        }
    }

    /// Whether the variables of a loop that nothing uses after it matter for its condition, or for one of the others.
    fn is_all_needed_in_loop(&mut self, g: &GraphRef, node: Node, is_used: impl Fn(Value) -> bool) -> bool {
        if g.outputs(node).all(&is_used) {
            return true;
        }
        self.begin(g);
        let (args, results) = (g.args(g.body(node)), g.results(g.body(node)));
        for (_, result) in g.outputs(node).zip(&results[1..]).filter(|(output, _)| is_used(*output)) {
            self.mark(*result);
        }
        // Most depend on the condition, so that is looked at first.
        self.mark(results[0]);
        g.outputs(node).zip(args).filter(|(output, _)| !is_used(*output)).all(|(_, variable)| {
            while !self.marks[variable.index()] {
                let Some(value) = self.open.pop() else { return false };
                self.needs(g, value);
            }
            true
        })
    }

    fn begin(&mut self, g: &GraphRef) {
        self.open.clear();
        self.marks.clear();
        self.marks.resize(g.value_type.len(), false);
    }

    /// @contract prune.live implements
    fn mark(&mut self, value: Value) {
        if !std::mem::replace(&mut self.marks[value.index()], true) {
            self.open.push(value);
        }
    }

    /// @contract prune.needs implements
    fn needs(&mut self, g: &GraphRef, value: Value) {
        match g.def(value) {
            Def::Argument(GraphRef::ROOT, _) => {}
            Def::Argument(region, at) => self.loop_variable(g, g.region_node[region.index()], at),
            Def::Output(node, at) => match g.op(node) {
                Op::Theta => self.loop_variable(g, node, at),
                Op::Gamma => {
                    self.mark(g.inputs(node)[0]);
                    g.regions_of(node).for_each(|region| self.mark(g.results(region)[at]));
                }
                _ => {
                    g.outputs(node).for_each(|output| self.mark(output));
                    g.inputs(node).iter().for_each(|input| self.mark(*input));
                }
            },
        }
    }

    /// @contract prune.needs implements
    fn loop_variable(&mut self, g: &GraphRef, node: Node, at: usize) {
        let (body, results) = (g.body(node), g.results(g.body(node)));
        let together = [g.inputs(node)[at], g.arg(body, at), results[at + 1], g.output(node, at), results[0]];
        together.into_iter().for_each(|value| self.mark(value));
    }
}

/// What stays of a graph, by what is needed of its values.
#[derive(Clone, Copy)]
struct Stays<'p, 'g> {
    g: &'p GraphRef<'g>,
    live: &'p [bool],
}

impl Stays<'_, '_> {
    fn value(self, value: Value) -> bool {
        self.live[value.index()]
    }

    /// A node stays if one of its outputs is needed, and with it all of its regions.
    fn node(self, node: Node) -> bool {
        self.g.outputs(node).any(|output| self.value(output))
    }

    fn region(self, region: Region) -> bool {
        let node = self.g.region_node[region.index()];
        node.is_none() || self.node(node)
    }

    /// Whether each input of a node stays. The variables of a loop go one by one.
    fn inputs(self, node: Node) -> impl Iterator<Item = bool> {
        let (is_loop, stays) = (self.g.op(node) == Op::Theta, self.node(node));
        let inputs = 0..self.g.inputs(node).len();
        inputs.map(move |at| if is_loop { self.value(self.g.output(node, at)) } else { stays })
    }

    /// Whether each result of a region stays. That of a choice or a loop goes with the output that it is for.
    fn results(self, region: Region) -> impl Iterator<Item = bool> {
        let g = self.g;
        let node = g.region_node[region.index()];
        let results = 0..g.results(region).len();
        results.map(move |at| match node.is_none() {
            true => true,
            false => match at.checked_sub(usize::from(g.op(node) == Op::Theta)) {
                Some(at) => self.value(g.output(node, at)),
                None => self.node(node),
            },
        })
    }

    /// @contract prune.region implements
    fn note(self, kept: &mut Kept<Table>) {
        let g = self.g;
        kept.clear();
        kept.set(Table::Regions, g.regions().map(|region| self.region(region)));
        kept.set(Table::Results, g.regions().flat_map(|region| self.results(region)));
        kept.set(Table::Nodes, g.nodes().map(|node| self.node(node)));
        kept.set(Table::Inputs, g.nodes().flat_map(|node| self.inputs(node)));
        kept.set(Table::Values, g.values().map(|value| self.value(value)));
        kept.set(Table::Context, g.args(GraphRef::ROOT).take(g.context.len()).map(|function| self.value(function)));
        // What happens to a variable in a region that goes does not happen any more.
        let stretches = || g.stretch_region.iter().map(|region| self.region(*region));
        kept.set(Table::Stretches, stretches());
        let events = |(stretch, stays)| g.events_in(stretch).map(move |_| stays);
        kept.set(Table::Events, (0..).zip(stretches()).flat_map(events));
        // Without all of its stretches, nobody could follow the code from one to the next.
        let is_whole = stretches().all(|stays| stays);
        kept.set(Table::Ways, g.way_to.iter().map(|_| is_whole));
    }
}
