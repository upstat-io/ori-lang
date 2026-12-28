//! A graph as text, for tests and for people.

use std::fmt;

use crate::graph::{GraphRef, Node, Region, Type, Value};
use crate::{Op, TypeKind};

impl fmt::Display for GraphRef<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.region(f, GraphRef::ROOT, 0)
    }
}

impl GraphRef<'_> {
    /// The type as text.
    pub fn type_name(&self, ty: Type) -> String {
        let name = self.type_name[ty.index()];
        let bits = self.type_size[ty.index()] * 8;
        match self.kind(ty) {
            TypeKind::Int => format!("i{bits}"),
            TypeKind::Uint => format!("u{bits}"),
            TypeKind::Tuple => {
                let parts: Vec<String> = self.parts(ty).iter().map(|t| self.type_name(*t)).collect();
                format!("({})", parts.join(", "))
            }
            TypeKind::Never => "!".into(),
            TypeKind::Function | TypeKind::Opaque if !name.is_none() => self.text_of(name).into(),
            kind => format!("{kind:?}").to_lowercase(),
        }
    }

    fn region(&self, f: &mut fmt::Formatter<'_>, region: Region, depth: usize) -> fmt::Result {
        let indent = "  ".repeat(depth);
        writeln!(f, "{indent}{region:?}({})", self.typed(self.args(region)))?;
        for node in self.nodes_in(region) {
            self.node(f, node, depth + 1)?;
        }
        writeln!(f, "{indent}  -> {}", list(self.results(region)))
    }

    fn node(&self, f: &mut fmt::Formatter<'_>, node: Node, depth: usize) -> fmt::Result {
        let indent = "  ".repeat(depth);
        let op = self.op(node);
        write!(f, "{indent}{} = {}", self.typed(self.outputs(node)), op.name())?;
        if let Some(bits) = self.constant(node) {
            write!(f, " {bits}")?;
        }
        if !self.inputs(node).is_empty() {
            write!(f, " {}", list(self.inputs(node)))?;
        }
        writeln!(f)?;
        self.regions_of(node).try_for_each(|region| self.region(f, region, depth + 1))
    }

    fn typed(&self, values: impl Iterator<Item = Value>) -> String {
        values.map(|v| format!("{v:?}: {}", self.type_name(self.type_of(v)))).collect::<Vec<_>>().join(", ")
    }
}

fn list(values: &[Value]) -> String {
    values.iter().map(|v| format!("{v:?}")).collect::<Vec<_>>().join(", ")
}

impl fmt::Display for Op {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name())
    }
}
