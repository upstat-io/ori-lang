//! A program that brings `std` with it without a word.
//~ the crate `std`
#![no_main]

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    42
}
