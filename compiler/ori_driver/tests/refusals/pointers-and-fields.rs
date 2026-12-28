//! Pointers of all kinds, types with fields, and blocks that run at another time.
#![no_std]
#![no_main]
#![allow(unused)]

#[link(name = "c")]
unsafe extern "C" {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

union Either {
    number: u32,
    other: i32,
}

struct Pair {
    first: u8,
    second: u8,
}

enum Choice {
    One { number: i32 },
}

fn part_of_a_tuple(of: i32) -> i32 {
    (of, 2).0 //~ tuples
}

fn part_of_a_struct() -> u8 {
    Pair { first: 1, second: 2 }.first //~ structs
}

fn part_of_a_union() -> u32 {
    unsafe { Either { number: 1 }.number } //~ unions
}

fn whole_union() {
    Either { number: 1 }; //~ unions
}

fn whole_struct() {
    Pair { first: 1, second: 2 }; //~ structs
}

fn one_of_an_enum() {
    Choice::One { number: 1 }; //~ enums
}

fn through_a_raw_pointer(pointer: *const i32) -> i32 {
    unsafe { *pointer } //~ raw pointers
}

fn address(of: i32) {
    &raw const of; //~ raw pointers
}

fn other_raw_pointer(pointer: *mut i32) -> *const i32 {
    pointer //~ raw pointers
}

fn reference(to: i32) {
    &to; //~ references
}

fn offset() -> usize {
    core::mem::offset_of!(Pair, second) //~ `core::mem::offset_of!`
}

fn before_it_runs() -> i32 {
    const { 1 + 1 } //~ `const` blocks
}

fn later() {
    async { 3 }; //~ `async` blocks
}

fn without_a_name() {
    || 3; //~ closures
}

fn checks(value: i32) {
    assert!(value == 1); //~ `assert!`
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
