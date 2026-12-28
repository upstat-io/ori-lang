//! The ways to do one thing or another: a branch without and with an alternative, a chain of them, a branch as a value,
//! conditions that are only looked at when they matter, and loops that end in different places.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, say, space};

fn size(value: u32) -> u8 {
    if value < 10 {
        b's'
    } else if value < 100 {
        b'm'
    } else {
        b'l'
    }
}

/// Says that it was asked.
fn asked(name: u8, answer: bool) -> bool {
    put(name);
    answer
}

/// The first number whose square has this rest, or zero.
fn root(rest: u32, modulus: u32) -> u32 {
    let mut candidate = 1;
    loop {
        if candidate * candidate % modulus == rest {
            break candidate;
        }
        if candidate == modulus {
            break 0;
        }
        candidate += 1;
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let value = 42;
    if value > 40 {
        say!('a' 'b' 'o' 'v' 'e' ' ');
    }
    if value % 2 == 1 {
        say!('o' 'd' 'd');
    } else {
        say!('e' 'v' 'e' 'n');
    }
    line();
    put(size(5));
    put(size(50));
    put(size(500));
    line();
    number(if value > 40 { 1 } else { 2 });
    line();
    // The second condition of `&&` matters only if the first is true, that of `||` only if it is false.
    let both = asked(b'a', false) && asked(b'b', true);
    let one = asked(b'c', true) || asked(b'd', true);
    let mixed = asked(b'e', true) && (asked(b'f', false) || asked(b'g', true));
    space();
    number(both as u64);
    number(one as u64);
    number(mixed as u64);
    line();
    number(root(2, 7) as u64);
    space();
    number(root(3, 7) as u64);
    line();
    // A block with a name can be left from within.
    let found = 'search: {
        let mut a = 1;
        while a < 50 {
            let mut b = a;
            while b < 50 {
                if a * a + b * b == 41 * 41 {
                    break 'search a * 100 + b;
                }
                b += 1;
            }
            a += 1;
        }
        0
    };
    number(found);
    line();
    0
}
