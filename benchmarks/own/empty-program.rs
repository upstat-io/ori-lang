//! A program that does nothing.
#![no_std]
#![no_main]

mod shared;

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
