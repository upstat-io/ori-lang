//! Builds a graph from the outside in.
//!
//! One builder makes many functions, one after another, and keeps its memory from each to the next.

use std::hash::{BuildHasher, Hash};
use std::ops::Range;

use hashbrown::HashTable;
use rustc_hash::{FxBuildHasher, FxHashMap};

use crate::graph::{EventKind, Graph, GraphRef, NONE, Node, Region, Span, Text, Type, Value};
use crate::{Number, Op, TypeKind};

const ROOT: Region = GraphRef::ROOT;

#[derive(Clone, Copy)]
struct DraftNode {
    op: Op,
    /// As in the finished graph. For a choice or a loop, its first region.
    arg: u32,
    span: Span,
    region: Region,
    /// The next node of the region.
    next: Node,
    /// Its part of `inputs`.
    inputs: Rows,
    /// Its outputs, as value numbers.
    outputs: Rows,
}

#[derive(Clone, Copy)]
struct DraftRegion {
    /// None for the function's own region.
    node: Node,
    /// Its nodes are a chain.
    first: Node,
    last: Node,
    nodes: u32,
    /// The arguments of a loop, as value numbers: those that its variables have from the start, and those for what only
    /// comes out of it.
    args: [Rows; 2],
    /// Its part of `results`.
    results: Rows,
}

/// Consecutive rows of some table.
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Rows {
    first: u32,
    count: u32,
}

impl Rows {
    /// The rows that have been added since there were `first` of them.
    pub fn since(first: usize, now: usize) -> Rows {
        Rows { first: first as u32, count: (now - first) as u32 }
    }

    pub fn range(self) -> Range<usize> {
        self.first as usize..(self.first + self.count) as usize
    }

    pub fn len(self) -> usize {
        self.count as usize
    }

    pub fn without_last(self) -> Rows {
        Rows { count: self.count - 1, ..self }
    }

    fn values(self) -> impl ExactSizeIterator<Item = Value> + Clone {
        self.range().map(|value| Value(value as u32))
    }
}

/// An unfinished choice.
#[derive(Debug)]
#[must_use = "a choice has to be ended"]
pub struct Choice {
    pub node: Node,
    /// The first of its regions. The others have the numbers right behind.
    first: Region,
    regions: usize,
}

impl Choice {
    pub fn region(&self, at: usize) -> Region {
        assert!(at < self.regions, "the choice has only {} regions", self.regions);
        Region(self.first.0 + at as u32)
    }
}

/// An unfinished loop.
#[derive(Debug)]
#[must_use = "a loop has to be ended"]
pub struct Loop {
    pub node: Node,
    pub region: Region,
    args: Rows,
}

impl Loop {
    /// What the loop's variables hold at the start of a round.
    pub fn args(&self) -> impl ExactSizeIterator<Item = Value> + Clone + use<> {
        self.args.values()
    }

    pub fn arg(&self, at: usize) -> Value {
        assert!(at < self.args.len(), "the loop has only {} variables", self.args.len());
        Value(self.args.first + at as u32)
    }
}

pub struct Builder {
    nodes: Vec<DraftNode>,
    regions: Vec<DraftRegion>,
    /// The type of each value.
    values: Vec<Type>,
    inputs: Vec<Value>,
    results: Vec<Value>,
    parameters: Vec<Value>,
    /// The functions and statics that the function refers to.
    context: Vec<(Text, Value)>,
    /// The same by symbol and type. A program can declare something from elsewhere more than once, and differently.
    by_symbol: FxHashMap<(Text, Type), Value>,
    here: Region,
    span: Span,
    /// The tables that are filled as they will be: types, constants, places, variables and texts.
    tables: Graph,
    types: HashTable<Type>,
    /// The types without a name and parts, by kind and size.
    plain_types: [Type; PLAIN_TYPES],
    texts: HashTable<Text>,
    numbers: Numbers,
}

/// A type without a name and parts is at most as many bytes large.
const LARGEST_PLAIN: usize = 16;
const PLAIN_TYPES: usize = TypeKind::ALL.len() * (LARGEST_PLAIN + 1);

/// The final order of everything, and for each draft its final number.
#[derive(Default)]
struct Numbers {
    region_order: Vec<Region>,
    node_order: Vec<Node>,
    regions: Vec<u32>,
    nodes: Vec<u32>,
    values: Vec<u32>,
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}

fn hash(of: impl Hash) -> u64 {
    FxBuildHasher.hash_one(of)
}

impl Builder {
    /// Starts a function. New nodes go into its own region.
    pub fn new() -> Self {
        let mut builder = Builder {
            nodes: vec![],
            regions: vec![],
            values: vec![],
            inputs: vec![],
            results: vec![],
            parameters: vec![],
            context: vec![],
            by_symbol: FxHashMap::default(),
            here: ROOT,
            span: Span::NONE,
            tables: Graph::default(),
            types: HashTable::new(),
            plain_types: [Type::NONE; PLAIN_TYPES],
            texts: HashTable::new(),
            numbers: Numbers::default(),
        };
        builder.start();
        builder
    }

    /// Forgets everything but the memory it lay in, and starts a function.
    pub fn restart(&mut self) {
        self.nodes.clear();
        self.regions.clear();
        self.values.clear();
        self.inputs.clear();
        self.results.clear();
        self.parameters.clear();
        self.context.clear();
        self.by_symbol.clear();
        self.here = ROOT;
        self.span = Span::NONE;
        self.tables.clear();
        self.types.clear();
        self.plain_types = [Type::NONE; PLAIN_TYPES];
        self.texts.clear();
        self.start();
    }

    fn start(&mut self) {
        self.tables.text_start.push(0);
        self.tables.type_parts.push(0);
        self.new_regions(Node::NONE, 1);
        self.begin_stretch();
    }

    /// The region that new nodes go into.
    pub fn here(&self) -> Region {
        self.here
    }

    pub fn go_to(&mut self, region: Region) {
        self.here = region;
    }

    /// Sets the place in the source that new nodes come from, and returns the one from before.
    pub fn at(&mut self, span: Span) -> Span {
        std::mem::replace(&mut self.span, span)
    }

    pub fn text(&mut self, text: &str) -> Text {
        let tables = &self.tables;
        let hash_of = |id: &Text| hash(tables.view().text_of(*id));
        let known = self.texts.entry(hash(text), |id| tables.view().text_of(*id) == text, hash_of);
        let next = Text(tables.text_start.len() as u32 - 1);
        let id = *known.or_insert(next).get();
        if id == next {
            self.tables.text.extend_from_slice(text.as_bytes());
            self.tables.text_start.push(self.tables.text.len() as u32);
        }
        id
    }

    pub fn ty(&mut self, kind: TypeKind, size: u32, name: &str, parts: &[Type]) -> Type {
        if name.is_empty() && parts.is_empty() && size as usize <= LARGEST_PLAIN {
            let at = kind as usize * (LARGEST_PLAIN + 1) + size as usize;
            if self.plain_types[at].is_none() {
                self.plain_types[at] = self.new_type(kind, size, Text::NONE, &[]);
            }
            return self.plain_types[at];
        }
        let name = if name.is_empty() { Text::NONE } else { self.text(name) };
        let tables = &self.tables;
        let row = |id: &Type| {
            let at = id.index();
            (tables.type_kind[at], tables.type_size[at], tables.type_name[at], tables.view().parts(*id))
        };
        let wanted = (kind, size, name, parts);
        let known = self.types.entry(hash(wanted), |id| row(id) == wanted, |id| hash(row(id)));
        let next = Type(tables.type_kind.len() as u32);
        let id = *known.or_insert(next).get();
        if id == next { self.new_type(kind, size, name, parts) } else { id }
    }

    fn new_type(&mut self, kind: TypeKind, size: u32, name: Text, parts: &[Type]) -> Type {
        self.tables.type_kind.push(kind);
        self.tables.type_size.push(size);
        self.tables.type_name.push(name);
        self.tables.type_part.extend_from_slice(parts);
        self.tables.type_parts.push(self.tables.type_part.len() as u32);
        Type(self.tables.type_kind.len() as u32 - 1)
    }

    pub fn state_type(&mut self) -> Type {
        self.ty(TypeKind::State, 0, "", &[])
    }

    pub fn bool_type(&mut self) -> Type {
        self.ty(TypeKind::Bool, 1, "", &[])
    }

    pub fn way_type(&mut self) -> Type {
        self.ty(TypeKind::Way, 4, "", &[])
    }

    /// Adds a place in the source, even if there is one like it already.
    pub fn span(&mut self, file: Text, lo: u32, hi: u32, origin: Span) -> Span {
        self.tables.span_file.push(file);
        self.tables.span_lo.push(lo);
        self.tables.span_hi.push(hi);
        self.tables.span_origin.push(origin);
        Span(self.tables.span_file.len() as u32 - 1)
    }

    /// Declares a variable, perhaps as the name of the parameter with this number. The variable's own number is what
    /// [`Builder::event`] takes.
    pub fn local(&mut self, name: &str, ty: Type, mutable: bool, parameter: Option<u32>) -> u32 {
        let name = self.text(name);
        self.tables.local_parameter.push(parameter.unwrap_or(NONE));
        self.tables.local_name.push(name);
        self.tables.local_type.push(ty);
        self.tables.local_span.push(self.span);
        self.tables.local_mutable.push(mutable.into());
        self.tables.local_name.len() as u32 - 1
    }

    pub fn local_type(&self, local: u32) -> Type {
        self.tables.local_type[local as usize]
    }

    /// Notes what happens to a variable at this place, as part of the last stretch.
    pub fn event(&mut self, kind: EventKind, local: u32, value: Option<Value>) {
        debug_assert!(self.is_in(self.last_stretch()), "a stretch lies in one region");
        self.tables.event_kind.push(kind);
        self.tables.event_local.push(local);
        self.tables.event_value.push(value.unwrap_or(Value::NONE));
        self.tables.event_span.push(self.span);
    }

    /// Begins a stretch of code in the current region, and returns its number. A function begins with one.
    pub fn begin_stretch(&mut self) -> u32 {
        self.tables.stretch_events.push(self.tables.event_kind.len() as u32);
        self.tables.stretch_region.push(self.here);
        self.last_stretch()
    }

    /// The stretch that was begun last.
    pub fn last_stretch(&self) -> u32 {
        self.tables.stretch_region.len() as u32 - 1
    }

    /// Whether the current region is the one that a stretch lies in.
    pub fn is_in(&self, stretch: u32) -> bool {
        self.tables.stretch_region[stretch as usize] == self.here
    }

    /// Notes that the code can go on with another stretch where one ends, or that the function can end there.
    pub fn way(&mut self, from: u32, to: Option<u32>) {
        self.tables.way_from.push(from);
        self.tables.way_to.push(to.unwrap_or(NONE));
    }

    pub fn type_of(&self, value: Value) -> Type {
        self.values[value.index()]
    }

    /// The type of a number.
    pub fn number(&self, value: Value) -> Number {
        let ty = self.type_of(value).index();
        Number { kind: self.tables.type_kind[ty], size: self.tables.type_size[ty] }
    }

    fn new_value(&mut self, ty: Type) -> Value {
        self.values.push(ty);
        Value(self.values.len() as u32 - 1)
    }

    /// Adds a value for each of these, of the same type, and tells their numbers.
    fn new_values_like(&mut self, values: impl Iterator<Item = Value>) -> Rows {
        let first = self.values.len();
        for value in values {
            self.new_value(self.type_of(value));
        }
        Rows::since(first, self.values.len())
    }

    /// Adds regions that belong to a node, and tells the first.
    fn new_regions(&mut self, node: Node, count: usize) -> Region {
        let first = Region(self.regions.len() as u32);
        let (none, args, results) = (Node::NONE, Default::default(), Rows::default());
        let region = DraftRegion { node, first: none, last: none, nodes: 0, args, results };
        self.regions.extend(std::iter::repeat_n(region, count));
        first
    }

    /// Adds a parameter to the function.
    pub fn parameter(&mut self, ty: Type) -> Value {
        let value = self.new_value(ty);
        self.parameters.push(value);
        value
    }

    /// The function or static with this symbol, as something the function refers to.
    pub fn context(&mut self, symbol: &str, ty: Type) -> Value {
        let symbol = self.text(symbol);
        if let Some(known) = self.by_symbol.get(&(symbol, ty)) {
            return *known;
        }
        let value = self.new_value(ty);
        self.by_symbol.insert((symbol, ty), value);
        self.context.push((symbol, value));
        value
    }

    /// Adds a node to the current region.
    pub fn node(&mut self, op: Op, arg: u32, inputs: &[Value], outputs: &[Type]) -> Node {
        let first = self.values.len();
        self.values.extend_from_slice(outputs);
        let outputs = Rows::since(first, self.values.len());
        self.append(op, arg, inputs, outputs)
    }

    /// Adds a choice or a loop, whose outputs are not known yet, and tells its first region.
    fn structure(&mut self, op: Op, regions: usize, inputs: &[Value]) -> (Node, Region) {
        let first = self.new_regions(Node(self.nodes.len() as u32), regions);
        (self.append(op, first.0, inputs, Rows::default()), first)
    }

    fn append(&mut self, op: Op, arg: u32, inputs: &[Value], outputs: Rows) -> Node {
        let first = self.inputs.len();
        self.inputs.extend_from_slice(inputs);
        let inputs = Rows::since(first, self.inputs.len());
        let id = Node(self.nodes.len() as u32);
        let region = &mut self.regions[self.here.index()];
        region.nodes += 1;
        let last = std::mem::replace(&mut region.last, id);
        if last.is_none() {
            region.first = id;
        } else {
            self.nodes[last.index()].next = id;
        }
        self.nodes.push(DraftNode { op, arg, span: self.span, region: self.here, next: Node::NONE, inputs, outputs });
        id
    }

    pub fn outputs(&self, node: Node) -> impl ExactSizeIterator<Item = Value> + use<> {
        self.nodes[node.index()].outputs.values()
    }

    pub fn output(&self, node: Node, at: usize) -> Value {
        let outputs = self.nodes[node.index()].outputs;
        assert!(at < outputs.len(), "{node:?} has no output {at}");
        Value(outputs.first + at as u32)
    }

    /// Adds a node with a single output and returns that.
    pub fn value(&mut self, op: Op, inputs: &[Value], ty: Type) -> Value {
        let node = self.node(op, 0, inputs, &[ty]);
        self.output(node, 0)
    }

    pub fn constant(&mut self, ty: Type, bits: u64) -> Value {
        self.tables.const_bits.push(bits);
        let node = self.node(Op::Const, self.tables.const_bits.len() as u32 - 1, &[], &[ty]);
        self.output(node, 0)
    }

    /// Begins a choice between regions, one for each value that `selector` can have from 0 on. All of them can be filled
    /// in turn with [`Builder::go_to`].
    pub fn begin_choice(&mut self, selector: Value, regions: usize) -> Choice {
        let (node, first) = self.structure(Op::Gamma, regions, &[selector]);
        Choice { node, first, regions }
    }

    /// What one region of a choice gives. Each of them has to say it once, before the choice ends.
    pub fn end_region(&mut self, region: Region, results: &[Value]) {
        let first = self.results.len();
        self.results.extend_from_slice(results);
        self.regions[region.index()].results = Rows::since(first, self.results.len());
    }

    /// Ends a choice and goes on after it. Its outputs are what its regions give.
    pub fn end_choice(&mut self, choice: Choice) -> Node {
        let results = self.regions[choice.first.index()].results;
        let all = choice.first.index()..choice.first.index() + choice.regions;
        assert!(
            self.regions[all].iter().all(|region| region.results.count == results.count),
            "every region of a choice gives as much as the others"
        );
        self.end(choice.node, results);
        choice.node
    }

    /// Begins a loop and goes into its body. `start` is what its variables hold before the first round.
    pub fn begin_loop(&mut self, start: &[Value]) -> Loop {
        let (node, region) = self.structure(Op::Theta, 1, start);
        let args = self.new_values_like(start.iter().copied());
        self.regions[region.index()].args[0] = args;
        self.here = region;
        Loop { node, region, args }
    }

    /// Ends a loop, which goes round again while `again` holds, and goes on after it. `last` are values that no round
    /// takes from the one before, and that only matter once the loop is over. The outputs are those for `next`, then
    /// those for `last`.
    pub fn end_loop(&mut self, body: Loop, again: Value, next: &[Value], last: &[Value]) -> Node {
        assert_eq!(body.args.len(), next.len(), "every variable of a loop needs its next value");
        let first = self.results.len();
        self.results.push(again);
        self.results.extend_from_slice(next);
        self.results.extend_from_slice(last);
        let results = Rows::since(first, self.results.len());
        self.regions[body.region.index()].results = results;
        self.here = self.nodes[body.node.index()].region;
        if !last.is_empty() {
            // Each of them needs something to start with.
            let first = self.inputs.len();
            self.inputs.extend_from_within(self.nodes[body.node.index()].inputs.range());
            for value in last {
                let start = self.undefined_first(self.type_of(*value));
                self.inputs.push(start);
            }
            self.nodes[body.node.index()].inputs = Rows::since(first, self.inputs.len());
            let args = self.new_values_like(last.iter().copied());
            self.regions[body.region.index()].args[1] = args;
        }
        self.end(body.node, Rows { first: results.first + 1, count: results.count - 1 });
        body.node
    }

    /// Makes an undefined value at the very beginning of the region.
    fn undefined_first(&mut self, ty: Type) -> Value {
        let region = self.here;
        let DraftRegion { first, last, .. } = self.regions[region.index()];
        let value = self.value(Op::Undef, &[], ty);
        let new = self.regions[region.index()].last;
        if first != new && !first.is_none() {
            self.nodes[last.index()].next = Node::NONE;
            self.nodes[new.index()].next = first;
            self.regions[region.index()].first = new;
            self.regions[region.index()].last = last;
        }
        value
    }

    /// Gives a choice or a loop its outputs, one for each of these results, and goes on after it.
    fn end(&mut self, node: Node, results: Rows) {
        self.here = self.nodes[node.index()].region;
        let first = self.values.len();
        for at in results.range() {
            self.new_value(self.type_of(self.results[at]));
        }
        self.nodes[node.index()].outputs = Rows::since(first, self.values.len());
    }

    /// Ends the function with its results and gives everything its final number. The graph stays here until the next
    /// function is started.
    pub fn finish(&mut self, results: &[Value]) -> GraphRef<'_> {
        self.end_region(ROOT, results);
        self.arrange();
        let mut graph = std::mem::take(&mut self.tables);
        self.write(&mut graph);
        self.tables = graph;
        self.tables.view()
    }

    /// Regions come breadth first, nodes region by region, and values as the arguments of all regions and then the
    /// outputs of all nodes.
    fn arrange(&mut self) {
        let Numbers { region_order, node_order, regions, nodes, values } = &mut self.numbers;
        region_order.clear();
        node_order.clear();
        region_order.push(ROOT);
        let mut at = 0;
        while at < region_order.len() {
            let mut node = self.regions[region_order[at].index()].first;
            while !node.is_none() {
                node_order.push(node);
                let draft = &self.nodes[node.index()];
                if draft.op.is_structural() {
                    let inner = self.regions[draft.arg as usize..].iter().take_while(|region| region.node == node);
                    region_order.extend((draft.arg..).map(Region).take(inner.count()));
                }
                node = draft.next;
            }
            at += 1;
        }
        fill(regions, self.regions.len(), region_order.iter().map(|region| region.0));
        fill(nodes, self.nodes.len(), node_order.iter().map(|node| node.0));
        let context = self.context.iter().map(|(_, value)| *value);
        let parameters = self.parameters.iter().copied();
        let arguments = region_order.iter().flat_map(|region| self.regions[region.index()].args).flat_map(Rows::values);
        let outputs = node_order.iter().flat_map(|node| self.nodes[node.index()].outputs.values());
        let all = context.chain(parameters).chain(arguments).chain(outputs);
        fill(values, self.values.len(), all.map(|value| value.0));
    }

    fn write(&self, graph: &mut Graph) {
        let Numbers { region_order, node_order, regions: new_region, nodes: new_node, values: new_value } =
            &self.numbers;
        let value = |v: &Value| Value(new_value[v.index()]);
        graph.context.extend(self.context.iter().map(|(symbol, _)| *symbol));
        graph.value_type.resize(self.values.len(), Type::NONE);
        for (ty, new) in self.values.iter().zip(new_value) {
            graph.value_type[*new as usize] = *ty;
        }

        let drafts = || node_order.iter().map(|old| &self.nodes[old.index()]);
        graph.node_op.extend(drafts().map(|node| node.op));
        graph.node_span.extend(drafts().map(|node| node.span));
        graph.node_region.extend(drafts().map(|node| Region(new_region[node.region.index()])));
        let arg = |node: &DraftNode| if node.op.is_structural() { new_region[node.arg as usize] } else { node.arg };
        graph.node_arg.extend(drafts().map(arg));
        for node in drafts() {
            graph.node_inputs.push(graph.input.len() as u32);
            graph.input.extend(self.inputs[node.inputs.range()].iter().map(value));
        }
        graph.node_inputs.push(graph.input.len() as u32);

        let mut nodes_before = 0;
        for (at, old) in region_order.iter().enumerate() {
            let region = &self.regions[old.index()];
            graph.region_node.push(if region.node.is_none() {
                Node::NONE
            } else {
                Node(new_node[region.node.index()])
            });
            graph.region_nodes.push(nodes_before);
            nodes_before += region.nodes;
            graph.region_args.push(graph.value_def.len() as u32);
            graph.region_results.push(graph.result.len() as u32);
            graph.result.extend(self.results[region.results.range()].iter().map(value));
            let args = match *old {
                ROOT => self.context.len() + self.parameters.len(),
                _ => region.args[0].len() + region.args[1].len(),
            };
            graph.value_def.extend(std::iter::repeat_n(at as u32, args));
        }
        graph.region_nodes.push(nodes_before);
        graph.region_args.push(graph.value_def.len() as u32);
        graph.region_results.push(graph.result.len() as u32);
        for (at, node) in drafts().enumerate() {
            graph.node_outputs.push(graph.value_def.len() as u32);
            graph.value_def.extend(std::iter::repeat_n(at as u32, node.outputs.len()));
        }
        graph.node_outputs.push(graph.value_def.len() as u32);

        for held in graph.event_value.iter_mut().filter(|v| !v.is_none()) {
            *held = value(held);
        }
        graph.stretch_events.push(graph.event_kind.len() as u32);
        for region in &mut graph.stretch_region {
            *region = Region(new_region[region.index()]);
        }
    }
}

/// Writes down for each old number its place in `order`.
fn fill(new: &mut Vec<u32>, count: usize, order: impl Iterator<Item = u32>) {
    new.clear();
    new.resize(count, NONE);
    for (at, old) in order.enumerate() {
        new[old as usize] = at as u32;
    }
}
