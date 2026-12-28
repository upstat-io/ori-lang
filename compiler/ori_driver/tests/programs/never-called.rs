//! Calls of a function that does not exist. No program gets to any of them, so there is nothing that is missing.
#![no_std]
#![no_main]
#![allow(clippy::all, unused_comparisons)]

mod shared;

use shared::show;

unsafe extern "C" {
    safe fn does_not_exist(of: i32) -> i32;
}

/// Another object file could call it. Only the linker knows that none does.
#[unsafe(no_mangle)]
pub extern "C" fn exported(of: i32) -> i32 {
    if of > 0 { only_from_there(of) } else { does_not_exist(of) }
}

fn only_from_there(of: i32) -> i32 {
    does_not_exist(of) - exported(of - 1)
}

/// Only code calls it that never runs.
fn from_nowhere(of: i32) -> i32 {
    does_not_exist(of) + 1
}

fn known(limit: i32) -> i32 {
    let mut given = 1;
    if 1 > 2 {
        given = from_nowhere(3);
    }
    if false || cfg!(windows) {
        given += does_not_exist(4);
    }
    while 3 == 8 {
        given += from_nowhere(limit);
    }
    if true || does_not_exist(5) > 0 {
        given += limit;
    }
    given
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(known(7) as i64);
    0
}
