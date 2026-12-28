//! Types that a program declares or gets from a library, and only knows by their address.
#![no_std]
#![no_main]
#![allow(clippy::all, dead_code)]

mod shared;

use core::cmp::Ordering;
use core::net::Ipv4Addr;

use shared::show;

enum Numbered {
    First = 3,
    Next,
    Negative = -7,
    AfterIt,
    InBraces = { 12 },
}

#[repr(u8)]
enum Letter {
    A = b'a',
    B,
    Last = 255,
}

#[repr(i64)]
enum Far {
    Least = -0x8000_0000_0000_0000,
    Greatest = 0x7fff_ffff_ffff_ffff,
}

struct Both {
    letter: Letter,
    bytes: [u8; 4],
}

unsafe extern "C" {
    fn calloc(count: usize, size: usize) -> *mut Both;
    fn free(what: *mut Both);
}

fn both(of: *mut Both) -> *mut Both {
    of
}

fn order(of: *const Ordering) -> *const Ordering {
    of
}

fn far(of: *const Far, _: *const Numbered) -> *const Far {
    of
}

fn address(of: *const Ipv4Addr) -> *const Ipv4Addr {
    of
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let made = both(unsafe { calloc(1, 8) });
    unsafe { free(made) };
    show(5);
    0
}
