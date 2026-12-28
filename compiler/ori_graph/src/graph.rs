//! One function as columns, and the ways to read them.

use std::fmt;
use std::ops::Range;

use crate::columns::{Cell, Holds, Kept, Plain, column_enum, columns};
use crate::{Number, Op, TypeKind};

/// Marks a place where a number is missing: the root region has no node, for example.
pub const NONE: u32 = u32::MAX;

macro_rules! ids {
    ($($(#[$doc:meta])* $name:ident $letter:literal,)*) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr(transparent)]
        pub struct $name(pub u32);

        impl $name {
            pub const NONE: $name = $name(NONE);

            #[inline]
            pub fn index(self) -> usize {
                self.0 as usize
            }

            #[inline]
            pub fn is_none(self) -> bool {
                self.0 == NONE
            }
        }

        impl From<usize> for $name {
            #[inline]
            fn from(row: usize) -> Self {
                $name(row as u32)
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                if self.is_none() { f.write_str(concat!($letter, "-")) } else { write!(f, concat!($letter, "{}"), self.0) }
            }
        }

        // SAFETY: a transparent wrapper around a plain number.
        #[expect(unsafe_code, reason = "it stands in columns")]
        unsafe impl Plain for $name {}
    )*};
}

ids! {
    /// A node: one operation, one choice or one loop.
    Node "n",
    /// What an output of a node or an argument of a region holds.
    Value "v",
    Region "r",
    Type "t",
    /// A place in the source.
    Span "s",
    Text "x",
}

column_enum! {
/// What happens to a variable.
EventKind {
    /// It is declared. Only one that names a parameter has a value from here on.
    Declare,
    /// Its declaration gives it a value. Where that comes from several ways, each of them has such an event.
    Init,
    /// The program gives it a value.
    Assign,
    /// The program makes its next value out of the one it has, as `x += 1` does.
    Update,
    /// Its value is used.
    Read,
    /// The program names it and does not look at its value, as `let _ = x;` does.
    Mention,
    /// Ways meet, or another round of a loop begins, and what it holds from here on comes out of that.
    Merge,
}
}

columns! {
    /// One function as a graph.
    ///
    /// The numbering is fixed by the graph's shape. Regions come breadth first from the function's own region, number 0.
    /// Nodes come region by region, each after everything it uses. Values are the arguments of all regions, then the
    /// outputs of all nodes. So the same function always gives the same columns, and whatever belongs to a node or a
    /// region lies together.
    ///
    /// A region sees what lies around it. Its nodes and results can use any value that has been made before the node
    /// that the region belongs to, however far out, and the arguments of the regions around it. So nothing has to be
    /// handed in, and a region alone does not say what its values mean without those around it.
    ///
    /// @contract graph.region implements
    Graph,
    /// A graph that lies somewhere else: in a [`Graph`], in a [`crate::Module`], or in a file.
    GraphRef,
    /// The tables of a graph.
    Table {
        Regions {
            /// The node the region belongs to. The function's own region has none.
            region_node: Node => RowOrNone(Nodes),
            region_nodes: u32 => Start(Nodes),
            /// Only the function's own region and those of loops have arguments.
            region_args: u32 => Start(Values),
            region_results: u32 => Start(Results),
        }
        /// What the regions give.
        Results {
            result: Value,
        }
        Nodes {
            node_op: Op,
            /// What the operation needs to know besides its inputs. See [`Op`].
            node_arg: u32 => Depends,
            node_region: Region,
            node_span: Span => RowOrNone(Spans),
            node_inputs: u32 => Start(Inputs),
            /// The outputs of the nodes come behind the arguments of the regions.
            node_outputs: u32 => Start(Values),
        }
        /// What the nodes take.
        Inputs {
            input: Value,
        }
        Values {
            value_type: Type,
            /// The region of an argument, or the node of an output.
            value_def: u32 => Depends,
        }
        /// The symbols of the functions and statics that the function refers to. They are the first arguments of its
        /// region, in this order. Its parameters and the state follow.
        Context {
            context: Text,
        }
        Types {
            type_kind: TypeKind,
            /// In bytes.
            type_size: u32,
            type_name: Text => RowOrNone(Texts),
            type_parts: u32 => Start(TypeParts),
        }
        /// The types that others consist of.
        TypeParts {
            type_part: Type,
        }
        Constants {
            const_bits: u64,
        }
        /// Places in the source.
        Spans {
            /// The file. Its name is the text.
            span_file: Text,
            /// First and one past the last byte, counted from the start of the file.
            span_lo: u32,
            span_hi: u32,
            /// For code written by a macro: the place where the macro was used.
            span_origin: Span => RowOrNone(Spans),
        }
        /// The variables of the function.
        Variables {
            local_name: Text,
            local_type: Type,
            local_span: Span => RowOrNone(Spans),
            /// 1 if declared `mut`.
            local_mutable: u8,
            /// The number of the parameter that the variable names, counted from 0. [`NONE`] for any other variable.
            local_parameter: u32,
        }
        /// What happens to the variables, in the order of the source.
        Events {
            event_kind: EventKind,
            event_local: u32 => Row(Variables),
            /// What the variable holds from here on, or what was read from it. None if it is declared without a value or
            /// only mentioned, and if a pass has removed the value.
            event_value: Value => RowOrNone(Values),
            event_span: Span => RowOrNone(Spans),
        }
        /// The code of the function in stretches: each is a piece that always runs from its beginning to its end. The
        /// function begins with the first one.
        Stretches {
            stretch_events: u32 => Start(Events),
            /// The region that the stretch lies in, all of it.
            stretch_region: Region,
        }
        /// The ways that the code can take from one stretch to another, in the order of those that they lead to. Only the
        /// ways back to the beginning of a loop come later, where the loop ends. No way is left once a pass has removed a
        /// stretch.
        Ways {
            /// The stretch that the way begins behind.
            way_from: u32 => Row(Stretches),
            /// The stretch that it leads to. [`NONE`] if the function ends there.
            way_to: u32 => RowOrNone(Stretches),
        }
        Texts {
            text_start: u32 => Start(Letters),
        }
        /// The bytes of all texts.
        Letters {
            text: u8,
        }
    }
}

macro_rules! rows_of {
    ($($name:ident: $table:ident,)*) => {$(
        impl Cell<Table> for $name {
            const HOLDS: Holds<Table> = Holds::Row(Table::$table);

            #[inline]
            fn renumber(self, new: impl FnOnce(u32) -> u32) -> Self {
                $name(new(self.0))
            }
        }
    )*};
}

rows_of! {
    Node: Nodes,
    Value: Values,
    Region: Regions,
    Type: Types,
    Span: Spans,
    Text: Texts,
}

/// One row of what happens to the variables.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Event {
    pub kind: EventKind,
    pub local: u32,
    pub value: Value,
    pub span: Span,
}

/// Where a value comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Def {
    Argument(Region, usize),
    Output(Node, usize),
}

#[inline]
fn span_of(starts: &[u32], at: usize) -> Range<usize> {
    starts[at] as usize..starts[at + 1] as usize
}

#[inline]
fn numbers<T: From<usize>>(range: Range<usize>) -> impl DoubleEndedIterator<Item = T> + ExactSizeIterator {
    range.map(T::from)
}

impl<'g> GraphRef<'g> {
    pub const ROOT: Region = Region(0);

    #[inline]
    pub fn nodes(&self) -> impl DoubleEndedIterator<Item = Node> + ExactSizeIterator + use<> {
        numbers(0..self.node_op.len())
    }

    #[inline]
    pub fn values(&self) -> impl DoubleEndedIterator<Item = Value> + ExactSizeIterator + use<> {
        numbers(0..self.value_type.len())
    }

    #[inline]
    pub fn regions(&self) -> impl DoubleEndedIterator<Item = Region> + ExactSizeIterator + use<> {
        numbers(0..self.region_node.len())
    }

    #[inline]
    pub fn op(&self, node: Node) -> Op {
        self.node_op[node.index()]
    }

    #[inline]
    pub fn inputs(&self, node: Node) -> &'g [Value] {
        &self.input[span_of(self.node_inputs, node.index())]
    }

    #[inline]
    pub fn outputs(&self, node: Node) -> impl DoubleEndedIterator<Item = Value> + ExactSizeIterator + use<> {
        numbers(span_of(self.node_outputs, node.index()))
    }

    #[inline]
    pub fn output(&self, node: Node, at: usize) -> Value {
        self.outputs(node).nth(at).expect("the node has that many outputs")
    }

    /// The regions of a choice or a loop. Any other node has none.
    #[inline]
    pub fn regions_of(&self, node: Node) -> impl DoubleEndedIterator<Item = Region> + ExactSizeIterator + use<> {
        let first = self.node_arg[node.index()] as usize;
        let count = match self.op(node).is_structural() {
            true => self.region_node[first..].iter().take_while(|n| **n == node).count(),
            false => 0,
        };
        numbers(first..first + count)
    }

    /// The only region of a loop.
    #[inline]
    pub fn body(&self, repetition: Node) -> Region {
        Region(self.node_arg[repetition.index()])
    }

    #[inline]
    pub fn nodes_in(&self, region: Region) -> impl DoubleEndedIterator<Item = Node> + ExactSizeIterator + use<> {
        numbers(span_of(self.region_nodes, region.index()))
    }

    #[inline]
    pub fn args(&self, region: Region) -> impl DoubleEndedIterator<Item = Value> + ExactSizeIterator + use<> {
        numbers(span_of(self.region_args, region.index()))
    }

    #[inline]
    pub fn arg(&self, region: Region, at: usize) -> Value {
        self.args(region).nth(at).expect("the region has that many arguments")
    }

    #[inline]
    pub fn results(&self, region: Region) -> &'g [Value] {
        &self.result[span_of(self.region_results, region.index())]
    }

    #[inline]
    pub fn def(&self, value: Value) -> Def {
        let owner = self.value_def[value.index()];
        let arguments = *self.region_args.last().expect("one more row than regions");
        if value.0 < arguments {
            Def::Argument(Region(owner), (value.0 - self.region_args[owner as usize]) as usize)
        } else {
            Def::Output(Node(owner), (value.0 - self.node_outputs[owner as usize]) as usize)
        }
    }

    /// The region that a value belongs to. It can be used there and in the regions inside.
    #[inline]
    pub fn home(&self, value: Value) -> Region {
        match self.def(value) {
            Def::Argument(region, _) => region,
            Def::Output(node, _) => self.node_region[node.index()],
        }
    }

    #[inline]
    pub fn type_of(&self, value: Value) -> Type {
        self.value_type[value.index()]
    }

    #[inline]
    pub fn kind(&self, ty: Type) -> TypeKind {
        self.type_kind[ty.index()]
    }

    #[inline]
    pub fn kind_of(&self, value: Value) -> TypeKind {
        self.kind(self.type_of(value))
    }

    #[inline]
    pub fn size_of(&self, value: Value) -> u32 {
        self.type_size[self.type_of(value).index()]
    }

    /// The type of a number.
    #[inline]
    pub fn number(&self, value: Value) -> Number {
        Number { kind: self.kind_of(value), size: self.size_of(value) }
    }

    #[inline]
    pub fn parts(&self, ty: Type) -> &'g [Type] {
        &self.type_part[span_of(self.type_parts, ty.index())]
    }

    /// The bits of a constant node.
    #[inline]
    pub fn constant(&self, node: Node) -> Option<u64> {
        (self.op(node) == Op::Const).then(|| self.const_bits[self.node_arg[node.index()] as usize])
    }

    pub fn text_of(&self, text: Text) -> &'g str {
        let bytes = &self.text[span_of(self.text_start, text.index())];
        std::str::from_utf8(bytes).expect("texts are only ever written from strings")
    }

    #[inline]
    pub fn event(&self, at: u32) -> Event {
        let at = at as usize;
        Event {
            kind: self.event_kind[at],
            local: self.event_local[at],
            value: self.event_value[at],
            span: self.event_span[at],
        }
    }

    pub fn events(&self) -> impl Iterator<Item = Event> {
        (0..self.event_kind.len()).map(move |at| self.event(at as u32))
    }

    /// The numbers of a stretch's events.
    pub fn events_in(&self, stretch: u32) -> Range<u32> {
        self.stretch_events[stretch as usize]..self.stretch_events[stretch as usize + 1]
    }

    /// The ways of the code: the stretch that each begins behind, and the one that it leads to.
    pub fn ways(&self) -> impl DoubleEndedIterator<Item = (u32, u32)> {
        self.way_from.iter().copied().zip(self.way_to.iter().copied())
    }

    /// This graph without the rows that go. As far as anything changes, it is written to `new`, which is empty. What stays
    /// must not refer to anything that goes, except where a column can say that there is none.
    ///
    /// @contract prune.region implements
    /// @contract prune.function implements
    pub fn keep<'n>(&self, kept: &Kept<Table>, new: &'n mut Graph) -> GraphRef<'n>
    where
        'g: 'n,
    {
        let nodes = kept.select(Table::Nodes, self.node_op.iter().zip(self.node_arg));
        new.node_arg.extend(nodes.map(|(op, arg)| match op {
            Op::Gamma | Op::Theta => kept.number(Table::Regions, *arg),
            Op::Const => kept.number(Table::Constants, *arg),
            _ => *arg,
        }));
        let arguments = self.node_outputs[0] as usize;
        let values = kept.select(Table::Values, self.value_def.iter().enumerate());
        new.value_def.extend(
            values.map(|(value, owner)| {
                kept.number(if value < arguments { Table::Regions } else { Table::Nodes }, *owner)
            }),
        );
        self.keep_rows(kept, new)
    }
}
