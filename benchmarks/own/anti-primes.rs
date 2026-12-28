//! The first twenty numbers that have more divisors than any smaller number.
#![no_std]
#![no_main]

mod shared;

use shared::{line, signed};

fn divisors(of: i32) -> i32 {
    let mut count = 1;
    let mut candidate = of / 2;
    while candidate >= 1 {
        count += (of % candidate == 0) as i32;
        candidate -= 1;
    }
    count
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut most = 0;
    let mut found = 0;
    let mut candidate = 0;
    loop {
        candidate += 1;
        let count = divisors(candidate);
        if count <= most {
            continue;
        }
        most = count;
        signed(candidate as i64);
        line();
        found += 1;
        if found == 20 {
            return 0;
        }
    }
}
