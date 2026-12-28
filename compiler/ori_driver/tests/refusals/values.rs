//! Types, literals and operators.
#![no_std]
#![no_main]
#![allow(dead_code, unused_variables)]

#[link(name = "c")]
unsafe extern "C" {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn wide(of: u128) -> u32 { //~ values of type `u128`
    1
}

fn wide_inside() {
    let wide = 1i128; //~ values of type `i128`
}

fn fractions() -> bool {
    1.5 < 2.5 //~ floating-point numbers | floating-point numbers
}

fn nothing() -> bool {
    () == () //~ this operator on values of type `()`
}

fn pairs() {
    let pair = (1, 2); //~ tuples
}

fn taken_apart(pair: i32) {
    let (first, second) = (pair, 2); //~ tuples
}

fn texts() {
    let text = "text"; //~ strings
}

fn matches(of: i32) -> i32 {
    match of { //~ `match`
        0 => 1,
        _ => 2,
    }
}

const LIMIT: i32 = 5; //~ constants

static COUNT: i32 = 6; //~ statics

fn names() -> i32 {
    LIMIT //~ constants
        + COUNT //~ statics
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    names()
}
