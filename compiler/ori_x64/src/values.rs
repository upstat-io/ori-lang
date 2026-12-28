//! What each value is while the program runs, and which nodes need code of their own.
//!
//! Several values of a graph can be one and the same thing: what a loop never changes is still what it was before the
//! loop, and what every way of a choice gives alike was there before the choice. All of them share one [`What`], so
//! nothing is ever moved just because it goes in or out of a region.

use ori_eval::compute;
use ori_graph::{Def, GraphRef, Node, Op, Order, Region, TypeKind, Value};

use crate::convention::takes_place;
use crate::rows::{Rows, fill};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    /// It takes no space: a state, `()`, a function.
    Nothing,
    /// Nobody looks at it.
    Undefined,
    /// A number known now. One without a sign that needs all 64 bits stands here as the signed one with the same bits.
    Number(i64),
    /// It is kept in a register or on the stack, under the name of this value.
    Kept(Value),
}

/// How a node becomes code.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    /// It needs none.
    Silent,
    /// It has code of its own.
    Code,
    /// It has code of its own, and the branch right behind that reads the answer from the processor's flags. Nothing
    /// else asks for it.
    Flags,
    /// A comparison that the only branch that asks for it makes itself.
    AtBranch,
}

#[derive(Default)]
pub struct Values {
    /// By value.
    what: Vec<What>,
    /// By node.
    role: Vec<Role>,
    /// By region: whether the program can come to its end.
    ends: Vec<bool>,
    /// By region: whether there is a call in it, or further inside, after which the program goes on.
    has_call: Vec<bool>,
    /// By node: the next one of its region that has code where it stands. None after the last.
    next: Vec<Node>,
    /// By region: its first node that has code where it stands. None if nothing happens in it.
    first: Vec<Node>,
    /// The names of all values that are read, and where in there stands what each node reads, and each region at its
    /// end.
    names: Vec<Value>,
    by_node: Vec<Rows>,
    at_end: Vec<Rows>,
    /// By value: how often it is read under its name.
    count: Vec<u32>,
    /// By region: the one whose end the program comes to when it comes to the end of this one. That is one further out
    /// if this region belongs to a choice behind which nothing follows.
    exit: Vec<Region>,
    /// For each region with an exit further out, what everything that is read there is when the program comes from here.
    given: Vec<Value>,
    given_by: Vec<Rows>,
    /// By value: another one that it is the same as, or itself.
    same: Vec<Value>,
}

impl Values {
    /// Finds out all of it for a function, in the memory that others have used before.
    pub fn find(&mut self, g: &GraphRef, order: &Order) {
        self.find_same(g, order);
        self.find_what(g);
        self.find_reads(g);
        self.find_branches(g);
        self.find_order(g);
        self.find_exits(g);
    }

    pub fn what(&self, value: Value) -> What {
        self.what[value.index()]
    }

    /// The name under which a value is kept, if it is.
    pub fn kept(&self, value: Value) -> Option<Value> {
        match self.what(value) {
            What::Kept(name) => Some(name),
            _ => None,
        }
    }

    pub fn role(&self, node: Node) -> Role {
        self.role[node.index()]
    }

    pub fn ends(&self, region: Region) -> bool {
        self.ends[region.index()]
    }

    pub fn has_call(&self, region: Region) -> bool {
        self.has_call[region.index()]
    }

    pub fn next(&self, node: Node) -> Node {
        self.next[node.index()]
    }

    pub fn first(&self, region: Region) -> Node {
        self.first[region.index()]
    }

    /// The names of the values that the code of a node reads. What only passes through a choice or a loop is not among
    /// them.
    pub fn reads(&self, node: Node) -> &[Value] {
        self.by_node[node.index()].of(&self.names)
    }

    /// The names of the values that are read where the program leaves a region.
    pub fn read_at_end(&self, region: Region) -> &[Value] {
        self.at_end[region.index()].of(&self.names)
    }

    /// By value: how often it is read under its name.
    pub fn counts(&self) -> &[u32] {
        &self.count
    }

    pub fn is_read(&self, value: Value) -> bool {
        self.count[value.index()] > 0
    }

    pub fn exit(&self, region: Region) -> Region {
        self.exit[region.index()]
    }

    /// For each value that is read at the end of the region's exit, in the same order, what it is when the program comes
    /// from here. Nothing if the region is its own exit, since then it is what it is.
    pub fn given(&self, region: Region) -> &[Value] {
        self.given_by[region.index()].of(&self.given)
    }

    /// The outputs of a choice or loop that are kept under their own name, each with its place among the outputs. What
    /// the others stand for was there before.
    pub fn own_outputs(&self, g: &GraphRef, node: Node) -> impl Iterator<Item = (usize, Value)> {
        g.outputs(node).enumerate().filter(|(_, output)| self.kept(*output) == Some(*output))
    }

    /// The node whose answer this is, if the only branch that uses it reads it from the flags.
    pub fn in_flags(&self, g: &GraphRef, name: Value) -> Option<Node> {
        match g.def(name) {
            Def::Output(node, at) => match self.role(node) {
                Role::AtBranch => Some(node),
                Role::Flags => (at == 1).then_some(node),
                Role::Silent | Role::Code => None,
            },
            Def::Argument(..) => None,
        }
    }

    /// Goes from the inside out: what every way out of a choice or a loop agrees on is the same outside.
    fn find_same(&mut self, g: &GraphRef, order: &Order) {
        self.same.clear();
        self.same.extend(g.values());
        fill(&mut self.ends, g.region_node.len(), true);
        fill(&mut self.has_call, g.region_node.len(), false);
        for region in g.regions().rev() {
            let (mut ends, mut has_call) = (true, false);
            for node in g.nodes_in(region) {
                match g.op(node) {
                    Op::Abort => ends = false,
                    Op::Call if returns(g, node) => has_call = true,
                    Op::Call => ends = false,
                    op if op.is_structural() => {
                        let mut goes_on = false;
                        for inside in g.regions_of(node).filter(|inside| self.ends(*inside)) {
                            goes_on = true;
                            has_call |= self.has_call(inside);
                        }
                        ends &= goes_on;
                        if op == Op::Gamma { self.join_choice(g, order, node) } else { self.join_loop(g, node) }
                    }
                    _ => {}
                }
            }
            self.ends[region.index()] = ends;
            self.has_call[region.index()] = has_call;
        }
    }

    fn join_choice(&mut self, g: &GraphRef, order: &Order, node: Node) {
        for (at, output) in g.outputs(node).enumerate().filter(|(_, output)| takes_place(g.kind_of(*output))) {
            if let Some(outer) = self.agreed(g, order, node, at) {
                self.same[output.index()] = outer;
            }
        }
    }

    /// The value from outside that all ways of a choice give as this result, as far as they come to an end and care.
    fn agreed(&mut self, g: &GraphRef, order: &Order, node: Node, at: usize) -> Option<Value> {
        let mut agreed = None;
        for way in g.regions_of(node) {
            if !self.ends(way) {
                continue;
            }
            let result = self.name(g.results(way)[at]);
            let place = match g.def(result) {
                Def::Output(maker, _) if g.op(maker) == Op::Undef => continue,
                Def::Output(maker, _) => order.node(maker),
                Def::Argument(region, _) => order.start(region),
            };
            let is_inside = order.node(node) < place && place < order.behind(node);
            if is_inside || *agreed.get_or_insert(result) != result {
                return None;
            }
        }
        agreed
    }

    fn join_loop(&mut self, g: &GraphRef, node: Node) {
        let body = g.body(node);
        for (at, (argument, output)) in g.args(body).zip(g.outputs(node)).enumerate() {
            if self.name(g.results(body)[at + 1]) == argument {
                self.same[argument.index()] = g.inputs(node)[at];
                self.same[output.index()] = g.inputs(node)[at];
            } else {
                // The place that holds the variable during the loop also holds what comes out of it.
                self.same[argument.index()] = output;
            }
        }
    }

    /// The value that this one is the same as, and that is the same as no other.
    fn name(&mut self, mut value: Value) -> Value {
        while self.same[value.index()] != value {
            let next = self.same[value.index()];
            self.same[value.index()] = self.same[next.index()];
            value = self.same[value.index()];
        }
        value
    }

    fn find_what(&mut self, g: &GraphRef) {
        let itself = |value: Value| if takes_place(g.kind_of(value)) { What::Kept(value) } else { What::Nothing };
        self.what.clear();
        self.role.clear();
        // Values are the arguments of all regions, then the outputs of all nodes.
        self.what.extend(g.regions().flat_map(|region| g.args(region)).map(itself));
        for node in g.nodes() {
            let mut role = Role::Silent;
            match g.op(node) {
                Op::Const => {
                    let bits = g.constant(node).expect("a constant has bits");
                    self.what.extend(g.outputs(node).map(|value| What::Number(g.number(value).read(bits) as i64)));
                }
                Op::Undef => self.what.extend(g.outputs(node).map(|value| match itself(value) {
                    What::Nothing => What::Nothing,
                    _ => What::Undefined,
                })),
                Op::Tuple => self.what.extend(g.outputs(node).map(itself)),
                _ => match self.known_outputs(g, node) {
                    Some(bits) => {
                        let numbers = g.outputs(node).zip(bits);
                        self.what.extend(numbers.map(|(value, bits)| What::Number(g.number(value).read(bits) as i64)));
                    }
                    None => {
                        role = Role::Code;
                        self.what.extend(g.outputs(node).map(itself));
                    }
                },
            }
            self.role.push(role);
        }
        for value in g.values() {
            let name = self.name(value);
            if name != value {
                self.what[value.index()] = self.what(name);
            }
        }
    }

    /// What a node gives, if it takes nothing but numbers known now.
    fn known_outputs(&self, g: &GraphRef, node: Node) -> Option<[u64; 2]> {
        let inputs = g.inputs(node);
        let mut bits = [0; 2];
        for (at, input) in inputs.iter().enumerate() {
            let What::Number(number) = self.what(*input) else { return None };
            *bits.get_mut(at)? = g.number(*input).write(number.into());
        }
        let (first, result) = (inputs.first()?, g.outputs(node).next()?);
        compute(g.op(node), g.number(*first), g.number(result), &bits[..inputs.len()])
    }

    /// Notes that a value is read, if it is kept anywhere.
    fn note(&mut self, value: Value) {
        if let What::Kept(name) = self.what(value) {
            self.names.push(name);
            self.count[name.index()] += 1;
        }
    }

    /// Notes what everything reads, with all code still in its own place.
    fn find_reads(&mut self, g: &GraphRef) {
        self.names.clear();
        self.by_node.clear();
        self.at_end.clear();
        fill(&mut self.count, g.value_type.len(), 0);
        for node in g.nodes() {
            let start = self.names.len();
            let inputs = g.inputs(node);
            match g.op(node) {
                _ if self.role(node) == Role::Silent => {}
                Op::Gamma => self.note(inputs[0]),
                Op::Theta => self.note_own(g, node, inputs),
                _ => inputs.iter().for_each(|input| self.note(*input)),
            }
            self.by_node.push(Rows::since(start, &self.names));
        }
        for region in g.regions() {
            let (node, mut results) = (g.region_node[region.index()], g.results(region));
            let mut start = self.names.len();
            if !self.ends(region) {
                // Nobody comes here.
            } else if node.is_none() {
                results.iter().for_each(|result| self.note(*result));
            } else {
                if g.op(node) == Op::Theta {
                    // There is room for both sides of a comparison, should the branch make that itself.
                    self.names.extend([Value::NONE; 2]);
                    start += 2;
                    if let Some(name) = self.kept(results[0]) {
                        start -= 1;
                        self.names[start] = name;
                        self.count[name.index()] += 1;
                    }
                    results = &results[1..];
                }
                self.note_own(g, node, results);
            }
            self.at_end.push(Rows::since(start, &self.names));
        }
    }

    /// Notes that each value is read which gives an output of a node something that was not there before.
    fn note_own(&mut self, g: &GraphRef, node: Node, from: &[Value]) {
        for (at, output) in g.outputs(node).enumerate() {
            if self.what(output) == What::Kept(output) {
                self.note(from[at]);
            }
        }
    }

    /// Finds the comparisons that a branch can make itself, and the answers that it can read from the flags.
    fn find_branches(&mut self, g: &GraphRef) {
        let mut last = Node::NONE;
        for region in g.regions() {
            let node = g.region_node[region.index()];
            if node == std::mem::replace(&mut last, node) {
                continue;
            }
            let is_loop = g.op(node) == Op::Theta;
            let (condition, home) = match is_loop {
                true => (g.results(region)[0], region),
                false if g.regions_of(node).len() == 2 => (g.inputs(node)[0], g.node_region[node.index()]),
                false => continue,
            };
            let Some(name) = self.kept(condition) else { continue };
            let Def::Output(maker, at) = g.def(name) else { continue };
            if self.count[name.index()] != 1 || g.node_region[maker.index()] != home {
                continue;
            }
            if g.op(maker).is_comparison() {
                self.role[maker.index()] = Role::AtBranch;
                let reads = std::mem::take(&mut self.by_node[maker.index()]);
                if is_loop { self.read_first(region, reads) } else { self.by_node[node.index()] = reads }
            } else if matches!(g.op(maker), Op::AddOverflow | Op::SubOverflow | Op::MulOverflow) && at == 1 && !is_loop
            {
                // The flags only last until the next code.
                let mut between = (maker.0 + 1..node.0).map(Node);
                if !between.all(|node| self.role(node) == Role::Silent) {
                    continue;
                }
                self.role[maker.index()] = Role::Flags;
                self.by_node[node.index()] = Rows::default();
            } else {
                continue;
            }
            self.count[name.index()] = 0;
        }
    }

    /// Replaces the condition among what is read at the end of a loop's body.
    fn read_first(&mut self, body: Region, reads: Rows) {
        let end = &mut self.at_end[body.index()];
        let results = end.start as usize + 1;
        let count = (reads.end - reads.start) as usize;
        end.start = (results - count) as u32;
        self.names.copy_within(reads.start as usize..reads.end as usize, results - count);
    }

    /// Whether a node has code where it stands.
    fn has_code(&self, node: Node) -> bool {
        matches!(self.role(node), Role::Code | Role::Flags)
    }

    fn find_order(&mut self, g: &GraphRef) {
        self.first.clear();
        fill(&mut self.next, g.node_op.len(), Node::NONE);
        for region in g.regions() {
            let mut next = Node::NONE;
            for node in g.nodes_in(region).rev() {
                self.next[node.index()] = next;
                if self.has_code(node) {
                    next = node;
                }
            }
            self.first.push(next);
        }
    }

    fn find_exits(&mut self, g: &GraphRef) {
        self.exit.clear();
        self.given.clear();
        self.given_by.clear();
        for region in g.regions() {
            let node = g.region_node[region.index()];
            let is_last = !node.is_none() && g.op(node) == Op::Gamma && self.next(node).is_none();
            if !is_last || !self.ends(region) {
                self.exit.push(region);
                self.given_by.push(Rows::default());
                continue;
            }
            let around = g.node_region[node.index()];
            let exit = self.exit(around);
            let start = self.given.len();
            let rows = if exit == around { self.at_end[around.index()] } else { self.given_by[around.index()] };
            for at in rows.start as usize..rows.end as usize {
                let value = if exit == around { self.names[at] } else { self.given[at] };
                self.given.push(match self.kept(value).map(|name| g.def(name)) {
                    Some(Def::Output(maker, at)) if maker == node => g.results(region)[at],
                    _ => value,
                });
            }
            self.exit.push(exit);
            self.given_by.push(Rows::since(start, &self.given));
        }
    }
}

/// Whether the program goes on after a call.
pub fn returns(g: &GraphRef, call: Node) -> bool {
    g.outputs(call).all(|output| g.kind_of(output) != TypeKind::Never)
}
