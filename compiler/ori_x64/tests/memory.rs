//! The memory in which one function was compiled does for the next.
#![expect(unsafe_code, reason = "whoever counts how often memory is asked for has to hand it out")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use ori_graph::Graph;
use ori_samples::{Random, VARIABLES, to_graph};
use ori_x64::Generator;

/// The system's memory, with a count of how often each thread asks for some.
struct Counted;

thread_local! {
    static COUNT: Cell<usize> = const { Cell::new(0) };
}

fn count() {
    COUNT.set(COUNT.get() + 1);
}

// SAFETY: every call is handed on to the system's allocator as it is.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        // SAFETY: whoever calls this keeps to the same rules.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        // SAFETY: as above.
        unsafe { System.dealloc(at, layout) }
    }

    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count();
        // SAFETY: as above.
        unsafe { System.realloc(at, layout, size) }
    }
}

#[global_allocator]
static MEMORY: Counted = Counted;

#[test]
fn a_function_like_those_before_it_needs_no_more_memory() {
    let mut random = Random::default();
    let graphs: Vec<Graph> = (0..500).map(|_| to_graph(&random.program(VARIABLES))).collect();
    let mut generator = Generator::default();
    let mut compile_all = || {
        let before = COUNT.get();
        graphs.iter().for_each(|graph| _ = generator.compile(&graph.view()));
        COUNT.get() - before
    };
    assert!(compile_all() > 0, "at first there is no memory yet");
    assert_eq!(compile_all(), 0);
    // Nothing is left of the functions before.
    for graph in &graphs {
        assert_eq!(generator.compile(&graph.view()), Generator::default().compile(&graph.view()));
    }
}
