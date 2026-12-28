//! All ways to give three departments different numbers from 1 to 7 that add up to 12, where the first is even.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, space};

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut police = 2;
    while police <= 7 {
        let mut sanitation = 1;
        while sanitation <= 7 {
            let mut fire = 1;
            while fire <= 7 {
                if police != sanitation && sanitation != fire && fire != police && police + sanitation + fire == 12 {
                    number(police);
                    space();
                    number(sanitation);
                    space();
                    number(fire);
                    line();
                    found += 1;
                }
                fire += 1;
            }
            sanitation += 1;
        }
        police += 2;
    }
    number(found);
    line();
    0
}
