//! The ways to call a function: without and with arguments, for its value or for what it does, inside another call, and
//! by a macro that takes any number of arguments. Arguments are handed over as copies.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, space};

fn without_arguments() -> u64 {
    7
}

fn with_two(first: u64, second: u64) -> u64 {
    first * 10 + second
}

fn for_what_it_does(value: u64) {
    number(value);
    space();
}

/// Changes only its own copy.
fn twice(mut value: u64) -> u64 {
    value *= 2;
    value
}

/// Never comes back to where it was called.
fn leave(status: i32) -> ! {
    unsafe extern "C" {
        fn exit(status: i32) -> !;
    }
    unsafe { exit(status) }
}

macro_rules! sum_of {
    () => { 0 };
    ($first:expr $(, $rest:expr)*) => { $first + sum_of!($($rest),*) };
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    fn inside_another(value: u64) -> u64 {
        value + 1
    }
    for_what_it_does(without_arguments());
    for_what_it_does(with_two(1, 2));
    for_what_it_does(with_two(with_two(1, 2), with_two(3, 4)));
    let value = 21;
    for_what_it_does(twice(value));
    for_what_it_does(value);
    for_what_it_does(inside_another(value));
    for_what_it_does(sum_of!());
    for_what_it_does(sum_of!(1, 2, 3, twice(4)));
    // The value may be left alone.
    let _ = without_arguments();
    line();
    leave(0)
}
