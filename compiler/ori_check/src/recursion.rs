//! Whether a function gets anywhere without calling itself.

use std::mem;

use ori_graph::{GraphRef, NONE};

use crate::ways::Neighbours;

/// If a function cannot get past the calls that it makes to itself, those of them that it can get to. `calls` says for
/// each in which stretch it lies, in the order in which they run, and the result holds the numbers of some of them.
/// `last` says the same of calls to other functions that never return.
///
/// None are found if a way leads past all of them: to the end of the function, around in a loop, or to one of the last
/// calls, since an error can come back from there. A way on which a check fails does not count.
pub fn endless(graph: &GraphRef, calls: &[u32], last: &[u32]) -> Vec<usize> {
    let mut found = vec![];
    if calls.is_empty() {
        return found;
    }
    let behind = Neighbours::behind(graph);
    let mut seen = vec![false; graph.stretch_region.len()];
    let mut open = vec![0];
    while let Some(stretch) = open.pop() {
        if mem::replace(&mut seen[stretch as usize], true) {
            continue;
        }
        let first = calls.partition_point(|call| *call < stretch);
        if calls.get(first) == Some(&stretch) {
            found.push(first);
            continue;
        }
        if last.binary_search(&stretch).is_ok() {
            return vec![];
        }
        for next in behind.of(stretch) {
            // Only the way back to the beginning of a loop leads to an earlier stretch.
            if *next == NONE || *next <= stretch {
                return vec![];
            }
            open.push(*next);
        }
    }
    found.sort_unstable();
    found
}
