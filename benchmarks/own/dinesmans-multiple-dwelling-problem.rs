//! Who lives on which of five floors, from what is known about five people. Every condition stands on a line of its own,
//! as early as the floors that it speaks of are known.
#![no_std]
#![no_main]

mod shared;

use shared::{line, say, signed};

fn are_adjacent(a: i8, b: i8) -> bool {
    a - b == 1 || b - a == 1
}

fn show(name: u8, floor: i8) {
    shared::put(name);
    say!(' ');
    signed(floor as i64);
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut baker = 0;
    while baker < 5 {
        baker += 1;
        if baker == 5 {
            continue;
        }
        let mut cooper = 0;
        while cooper < 5 {
            cooper += 1;
            if cooper == 1 || cooper == baker {
                continue;
            }
            let mut fletcher = 0;
            'fletcher: while fletcher < 5 {
                fletcher += 1;
                if fletcher == 1 || fletcher == 5 || are_adjacent(fletcher, cooper) {
                    continue;
                }
                if fletcher == baker || fletcher == cooper {
                    continue;
                }
                let mut miller = cooper;
                while miller < 5 {
                    miller += 1;
                    if miller == baker || miller == fletcher {
                        continue;
                    }
                    // The floors add up to 15, so the last one is known.
                    let smith = 15 - baker - cooper - fletcher - miller;
                    if are_adjacent(smith, fletcher) {
                        continue 'fletcher;
                    }
                    show(b'B', baker);
                    show(b'C', cooper);
                    show(b'F', fletcher);
                    show(b'M', miller);
                    show(b'S', smith);
                }
            }
        }
    }
    0
}
