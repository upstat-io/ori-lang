//! Where to find what the names in a function body mean.

use rustc_ast::NodeId;

/// What the names in the body of a function mean, by the numbers of the nodes that stand for them.
///
/// Most names mean a variable of the body itself, which takes no more than the variable's place.
/// The others come up again and again, so what each of them means is recorded for one of its nodes
/// only, and all others refer to that one.
///
/// The nodes of a body have numbers in a row, but what comes out of a call of a macro has a row of
/// its own, which can lie far away. So there are places only for the pages that have a node on them.
#[derive(Debug)]
pub struct BodyNames {
    /// The pages in their order. Each has [`PAGE`] numbers in a row.
    pages: Vec<u32>,
    /// A place for each number on these pages, one page after the other.
    table: Vec<Packed>,
}

/// How many numbers there are on a page.
const PAGE: usize = 16;

/// What a node of a function body means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyName {
    /// The variable that this pattern declares, or the loop or block that a label belongs to.
    Local(NodeId),
    /// Whatever has been recorded for this node, if anything has.
    Recorded(NodeId),
}

impl BodyName {
    fn node(self) -> NodeId {
        match self {
            BodyName::Local(node) | BodyName::Recorded(node) => node,
        }
    }
}

/// A [`BodyName`] in four bytes: whether it is a local one in the highest bit, and in the others
/// the place of its node, plus one. Zero is a place without a name.
#[derive(Clone, Copy, Debug)]
struct Packed(u32);

impl Packed {
    const NO_NAME: Packed = Packed(0);
    const LOCAL: u32 = 1 << 31;

    fn new(name: BodyName, place: usize) -> Packed {
        let place = place as u32 + 1;
        match name {
            BodyName::Local(_) => Packed(place | Packed::LOCAL),
            BodyName::Recorded(_) => Packed(place),
        }
    }

    fn place(self) -> Option<usize> {
        (self.0 & !Packed::LOCAL).checked_sub(1).map(|place| place as usize)
    }

    fn is_local(self) -> bool {
        self.0 & Packed::LOCAL != 0
    }
}

impl BodyNames {
    /// For a body whose names have all been recorded one by one.
    pub const NONE: BodyNames = BodyNames { pages: Vec::new(), table: Vec::new() };

    /// Puts together what the nodes of a body mean. The nodes that others refer to have to be among
    /// them.
    pub fn new(names: &[(NodeId, BodyName)]) -> BodyNames {
        let mut pages: Vec<u32> = Vec::new();
        for (node, _) in names {
            let page = page_of(*node);
            if pages.last() != Some(&page) {
                pages.push(page);
            }
        }
        pages.sort_unstable();
        pages.dedup();
        pages.shrink_to_fit();
        let places = pages.len() * PAGE;
        assert!(places < Packed::LOCAL as usize, "too many names in the body of a function");

        let mut body = BodyNames { pages, table: vec![Packed::NO_NAME; places] };
        for (node, name) in names {
            let [place, target] = [*node, name.node()].map(|node| body.place(node));
            let target = target.expect("whatever a name refers to is one of the nodes");
            body.table[place.expect("there is a page for each node")] = Packed::new(*name, target);
        }
        body
    }

    /// What this node means. For all that is not in the table, it is what has been recorded for the
    /// node itself.
    #[inline]
    pub fn get(&self, node: NodeId) -> BodyName {
        let Some(name) = self.place(node).map(|place| self.table[place]) else {
            return BodyName::Recorded(node);
        };
        match name.place() {
            None => BodyName::Recorded(node),
            Some(place) if name.is_local() => BodyName::Local(self.node(place)),
            Some(place) => BodyName::Recorded(self.node(place)),
        }
    }

    /// Where the node with this number is to be found, if its page is there.
    #[inline]
    fn place(&self, node: NodeId) -> Option<usize> {
        let page = page_of(node);
        // Without macros, all pages lie in a row.
        let in_a_row = page.wrapping_sub(*self.pages.first()?) as usize;
        let at = match self.pages.get(in_a_row) {
            Some(found) if *found == page => in_a_row,
            _ => self.pages.binary_search(&page).ok()?,
        };
        Some(at * PAGE + node.as_usize() % PAGE)
    }

    fn node(&self, place: usize) -> NodeId {
        NodeId::from_usize(self.pages[place / PAGE] as usize * PAGE + place % PAGE)
    }
}

fn page_of(node: NodeId) -> u32 {
    (node.as_usize() / PAGE) as u32
}
