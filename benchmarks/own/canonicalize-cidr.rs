//! Ranges of network addresses with the bits set to zero that do not belong to the network.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, say};

fn show(address: u32, network_bits: u32) {
    let mut place = 32;
    while place > 0 {
        place -= 8;
        number((address >> place & 255) as u64);
        put(if place > 0 { b'.' } else { b'/' });
    }
    number(network_bits as u64);
}

fn canonical(address: u32, network_bits: u32) -> u32 {
    // Moving a word by all of its 32 bits is not defined, so a network without bits is a case of its own.
    if network_bits == 0 { 0 } else { address & !0 << (32 - network_bits) }
}

fn report(a: u32, b: u32, c: u32, d: u32, network_bits: u32) {
    let address = a << 24 | b << 16 | c << 8 | d;
    show(address, network_bits);
    say!(' ' '-' '>' ' ');
    show(canonical(address, network_bits), network_bits);
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    report(87, 70, 141, 1, 22);
    report(36, 18, 154, 103, 12);
    report(62, 62, 197, 11, 29);
    report(67, 137, 119, 181, 4);
    report(161, 214, 74, 21, 24);
    report(184, 232, 176, 184, 18);
    report(10, 207, 219, 251, 32);
    report(10, 207, 219, 251, 0);
    0
}
