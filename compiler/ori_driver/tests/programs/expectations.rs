//! Lints that a program expects. Whoever does not look for one cannot say that there was nothing to find.
#![no_std]
#![no_main]
#![deny(warnings)]
#![feature(lint_reasons)]
#![allow(stable_features)]

mod shared;

use shared::{line, show};

fn unused(#[expect(unused_variables)] parameter: i32) -> i32 {
    #[expect(unused_mut)]
    let mut fixed = 1;
    #[expect(unused_assignments)]
    let mut set = 2;
    set = 3;
    fixed + set
}

#[expect(unconditional_recursion, reason = "nobody calls it")]
fn endless(of: i32) -> i32 {
    endless(of)
}

#[expect(unused)]
fn in_a_group(of: i32) -> i32 {
    let mut never_read = 4;
    5
}

#[expect(unused_variables, unused_must_use)]
fn two_at_once(of: i32) {
    1 + 2;
}

/// The other lints work as always.
#[expect(dead_code)]
fn nobody_calls() {}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(unused(1) as i64);
    if unused(2) == 5 {
        show(endless(1) as i64);
    }
    show(in_a_group(3) as i64);
    two_at_once(4);
    line();
    0
}
