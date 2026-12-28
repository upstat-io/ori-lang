//! Calls of macros, whose results hold further calls, macros, functions, types and patterns.
#![no_std]
#![no_main]

mod shared;

use shared::{line, show};

macro_rules! seven_times {
    ($($what:tt)*) => {
        $($what)* $($what)* $($what)* $($what)* $($what)* $($what)* $($what)*
    };
}

macro_rules! increase {
    ($number:ident) => {
        $number += 1;
    };
}

/// These calls are too many to be expanded in one go.
fn many_calls() -> i64 {
    let mut count = 0;
    seven_times! { seven_times! { seven_times! { seven_times! { increase!(count); } } } }
    count
}

macro_rules! double {
    ([] $($what:tt)*) => { $($what)* };
    ([$step:tt $($steps:tt)*] $($what:tt)*) => { double!([$($steps)*] $($what)* $($what)*); };
}

/// What comes out of the last of these calls is very long.
fn long_result() -> i64 {
    let mut sum = 0;
    double!([1 2 3 4 5 6 7 8 9 10] { let more = sum + 1; sum = more; });
    sum
}

macro_rules! sum {
    ($one:expr) => { $one };
    ($one:expr, $($more:expr),+) => { $one + sum!($($more),+) };
}

macro_rules! own_variable {
    ($value:expr) => {{
        let value = 100;
        value + 2 * $value
    }};
}

fn calls_in_arguments() -> i64 {
    let value = 3;
    own_variable!(value) + own_variable!(own_variable!(sum!(value, 4, own_variable!(5))))
}

macro_rules! define {
    ($name:ident = $value:expr) => {
        macro_rules! $name {
            () => { $value };
        }
    };
}

define!(outside = 40);

fn macros_from_calls() -> i64 {
    let first = outside!() + outside!();
    define!(inside = first * 10);
    define!(from_both = inside!() + outside!());
    from_both!() + inside!()
}

fn one_name_for_two() -> i64 {
    macro_rules! which {
        () => { 1 };
    }
    let first = which!();
    macro_rules! which {
        () => { 2 };
    }
    first * 10 + which!()
}

macro_rules! functions {
    ($($name:ident adds $value:expr),*) => {
        $(
            fn $name(of: i64) -> i64 {
                macro_rules! result {
                    () => { of + $value };
                }
                result!()
            }
        )*
    };
}

functions!(add_five adds 5, add_six adds sum!(1, 2, 3));

macro_rules! square {
    ($value:expr) => {{
        fn square(of: i64) -> i64 {
            of * of
        }
        square($value)
    }};
}

macro_rules! whole {
    (long) => { i64 };
    (short) => { i16 };
}

macro_rules! named {
    ($name:ident) => { $name };
}

fn types_and_patterns() -> whole!(long) {
    let named!(small): whole!(short) = -3;
    small as whole!(long) * 2
}

macro_rules! imported {
    () => { 12 };
}
use imported as renamed;

#[macro_use]
mod macros {
    macro_rules! from_module {
        () => { 13 + renamed!() };
    }
}

// The name of the file cannot be put together before the calls in front of it are expanded.
macro_rules! folder {
    ($name:ident) => {
        define!($name = "shared/");
    };
}
folder!(folder_of_parts);
include!(concat!("", concat!(folder_of_parts!(), "included", ".rs")));

fn loops() -> i64 {
    let mut left = sum!(3, 4);
    let mut rounds = 0;
    while named!(left) > 0 {
        left -= 1;
        if left == sum!(1, 1) {
            increase!(left);
            increase!(rounds);
            left -= named!(rounds);
            continue;
        }
        increase!(rounds);
    }
    rounds
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(many_calls());
    show(long_result());
    show(calls_in_arguments());
    show(macros_from_calls());
    show(one_name_for_two());
    show(add_five(1));
    show(add_six(1));
    show(square!(3) + square!(square!(2)));
    show(types_and_patterns());
    show(from_module!());
    show(included(from_the_file!()));
    show(loops());
    line();
    0
}
