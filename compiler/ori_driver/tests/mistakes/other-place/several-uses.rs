//! Several uses of a variable without a value. Both compilers show only one for each variable: ori the first in the source,
//! and rustc the first in the order in which it goes through the branches.
#![no_std]
#![no_main]
#![allow(unused)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn leaves(value: i32) -> ! {
    loop {}
}

fn in_a_branch_that_leaves(c: bool) -> i32 {
    let a: i32;
    if c {
        leaves(a)
    }
    a
}

fn in_a_branch_that_returns(c: bool) -> i32 {
    let b: i32;
    if c {
        return b;
    }
    b + 1
}

fn in_both_branches(c: bool) -> i32 {
    let d: i32;
    if c { d + 1 } else { d + 2 }
}

fn in_a_loop_and_after_it(n: i32) -> i32 {
    let e: i32;
    while n > 0 {
        if n == 3 {
            break;
        }
        leaves(e);
    }
    e
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
