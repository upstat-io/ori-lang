//! Constants that are more than a literal, also where nobody needs to know their value.
#![no_std]
#![no_main]
#![allow(unused)]

#[link(name = "c")]
unsafe extern "C" {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

const LIMIT: usize = 4; //~ constants

const fn four() -> usize {
    4
}

type Literal = [u8; 4];

type InBraces = [u8; { 4 }];

type Sum = [u8; 2 + 2]; //~ constants that have to be computed

type ByName = [u8; LIMIT]; //~ constants that have to be computed

type Called = [u8; four()]; //~ constants that have to be computed

struct Field {
    of: [u8; 3 + 1], //~ constants that have to be computed
}

struct Usual<const N: usize = { 2 * 2 }>; //~ constants that have to be computed

fn parameter(of: *const [u8; 5 - 1]) {} //~ constants that have to be computed

fn of_a_literal(of: *const [u8; 4]) -> *const [u8; 4] {
    of
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
