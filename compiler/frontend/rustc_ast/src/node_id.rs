use std::cell::Cell;
use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};

use rustc_data_structures::stable_hash::{StableHash, StableHashCtxt, StableHasher};
use rustc_span::LocalExpnId;

rustc_index::newtype_index! {
    /// Identifies an AST node.
    ///
    /// This identifies top-level definitions, expressions, and everything in between.
    /// This is later turned into [`DefId`] and `HirId` for the HIR.
    ///
    /// [`DefId`]: rustc_span::def_id::DefId
    #[encodable]
    #[orderable]
    #[debug_format = "NodeId({})"]
    pub struct NodeId {
        /// The [`NodeId`] used to represent the root of the crate.
        const CRATE_NODE_ID = 0;
    }
}

impl StableHash for NodeId {
    #[inline]
    fn stable_hash<Hcx: StableHashCtxt>(&self, _: &mut Hcx, _: &mut StableHasher) {
        // This impl is never called but is necessary for types implementing `StableHash` such as
        // `MainDefinition` and `DocLinkResMap` (both of which occur in `ResolverGlobalCtxt`).
        panic!("Node IDs should not appear in incremental state");
    }
}

rustc_data_structures::define_id_collections!(NodeMap, NodeSet, NodeMapEntry, NodeId);

/// What nodes have until they get a number. The parser gives numbers to the nodes in function
/// bodies and in what macro calls turn into, and everybody else gets one while macros are being
/// expanded.
pub const DUMMY_NODE_ID: NodeId = NodeId::MAX;

impl NodeId {
    /// The parser's numbers begin here. All others are smaller.
    pub const FIRST_PARSED: u32 = 1 << 31;

    /// Whether a node that is met while macros are being expanded still needs the number that it
    /// keeps. One from the parser does not do then, since the node may have been copied.
    pub fn is_unsettled(self) -> bool {
        self.as_u32() >= Self::FIRST_PARSED
    }

    /// The number that comes so many numbers behind this one, for those who do not parse.
    pub fn skip(self, count: usize) -> Self {
        let next = self.as_usize() + count;
        assert!(next <= Self::FIRST_PARSED as usize, "input too large; ran out of NodeIds");
        NodeId::from_usize(next)
    }

    pub fn placeholder_from_expn_id(expn_id: LocalExpnId) -> Self {
        NodeId::from_u32(expn_id.as_u32())
    }

    pub fn placeholder_to_expn_id(self) -> LocalExpnId {
        LocalExpnId::from_u32(self.as_u32())
    }
}

/// Hands out the numbers that begin at [`NodeId::FIRST_PARSED`].
#[derive(Debug)]
pub struct ParsedNumbers(AtomicU32);

impl ParsedNumbers {
    pub fn new() -> Self {
        ParsedNumbers(AtomicU32::new(NodeId::FIRST_PARSED))
    }

    /// Takes so many numbers in a row and gives the first of them, if there are still enough.
    pub fn take(&self, count: u32) -> Option<NodeId> {
        let after = |next: u32| next.checked_add(count).filter(|end| *end < NodeId::MAX_AS_U32);
        self.0.try_update(Ordering::Relaxed, Ordering::Relaxed, after).ok().map(NodeId::from_u32)
    }
}

/// Numbers in a row, for the nodes that one parser makes.
#[derive(Debug)]
pub struct NodeNumbers {
    next: Cell<NodeId>,
    end: NodeId,
}

impl NodeNumbers {
    /// So many numbers from `first` on, which nobody else gives out.
    pub fn new(first: NodeId, count: u32) -> Self {
        NodeNumbers { next: Cell::new(first), end: first + count as usize }
    }

    /// The number for the next node, or [`DUMMY_NODE_ID`] if none is left.
    pub fn next(&self) -> NodeId {
        let next = self.next.get();
        if next == self.end { DUMMY_NODE_ID } else { self.next.replace(next + 1) }
    }

    /// Whether there are some left, so that everybody who asked has got one.
    pub fn are_left(&self) -> bool {
        self.next.get() != self.end
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.as_u32(), f)
    }
}
