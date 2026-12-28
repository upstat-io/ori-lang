//! The order in which a function runs, as numbers that can be compared.

use crate::graph::{Def, GraphRef, Node, Region, Value};

/// Where everything stands when a function is written down in one line: a node, then what its regions hold, one region
/// after another, and then the next node of its own region. At the end of each region is a place where its results are
/// read.
///
/// So whether something lies inside of something else, or behind it, is a question of a few comparisons, however deeply
/// it is nested.
#[derive(Default, Debug)]
pub struct Order {
    /// By node: its own place, and the last one inside of it.
    node: Vec<Places>,
    /// By region: its first place, which is that of its first node if it has one, and its last, where its results are
    /// read.
    region: Vec<Places>,
}

/// All places from one to another, with both of them.
#[derive(Clone, Copy, Default, Debug)]
pub struct Places {
    pub first: u32,
    pub last: u32,
}

impl Places {
    /// @contract order.can_see implements
    #[inline]
    pub fn contains(self, place: u32) -> bool {
        self.first <= place && place <= self.last
    }
}

impl Order {
    pub fn of(graph: &GraphRef) -> Order {
        let mut order = Order::default();
        order.find(graph);
        order
    }

    /// Finds the order of another graph, in the same memory.
    ///
    /// @contract order.size implements
    pub fn find(&mut self, g: &GraphRef) {
        let Order { node: nodes, region: regions } = self;
        // At first a region's last place counts from its own beginning.
        regions.clear();
        regions.extend(g.region_nodes.windows(2).map(|nodes| Places { first: 0, last: nodes[1] - nodes[0] }));
        // A region comes behind the one that its node lies in, so from the last one on, all inside of it are complete.
        for (region, node) in g.region_node.iter().enumerate().skip(1).rev() {
            let inside = regions[region].last + 1;
            regions[g.node_region[node.index()].index()].last += inside;
        }
        nodes.clear();
        nodes.resize(g.node_op.len(), Places::default());
        for region in g.regions() {
            let mut next = regions[region.index()].first;
            for node in g.nodes_in(region) {
                let first = next;
                for inside in g.regions_of(node) {
                    let places = &mut regions[inside.index()];
                    places.first = next + 1;
                    places.last += next + 1;
                    next = places.last;
                }
                nodes[node.index()] = Places { first, last: next };
                next += 1;
            }
        }
    }

    #[inline]
    pub fn node(&self, node: Node) -> u32 {
        self.node[node.index()].first
    }

    /// The first place behind a node and everything inside of it.
    #[inline]
    pub fn behind(&self, node: Node) -> u32 {
        self.node[node.index()].last + 1
    }

    /// All places in a region and further inside.
    ///
    /// @contract order.reaches implements
    #[inline]
    pub fn places(&self, region: Region) -> Places {
        self.region[region.index()]
    }

    #[inline]
    pub fn start(&self, region: Region) -> u32 {
        self.places(region).first
    }

    /// The place where the results of a region are read.
    #[inline]
    pub fn end(&self, region: Region) -> u32 {
        self.places(region).last
    }

    /// Where a value can be used: in the region that it belongs to and further inside, once it has been made.
    ///
    /// @contract order.can_see implements
    #[inline]
    pub fn places_of(&self, g: &GraphRef, value: Value) -> Places {
        match g.def(value) {
            Def::Argument(region, _) => self.places(region),
            Def::Output(maker, _) => self.places_after(g, maker),
        }
    }

    /// Where the outputs of a node can be used.
    ///
    /// @contract order.reaches implements
    #[inline]
    pub fn places_after(&self, g: &GraphRef, node: Node) -> Places {
        Places { first: self.behind(node), last: self.end(g.node_region[node.index()]) }
    }
}
