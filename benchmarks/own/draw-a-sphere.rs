//! Draws a ball in characters. The light comes from the upper left, and how much of it a place gets is worked out in
//! whole numbers. A character is taken to be twice as high as it is wide.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::square_root;
use shared::{line, put};

fn shade(level: i64) -> u8 {
    if level == 0 {
        b'.'
    } else if level == 1 {
        b':'
    } else if level == 2 {
        b'!'
    } else if level == 3 {
        b'*'
    } else if level == 4 {
        b'o'
    } else if level == 5 {
        b'e'
    } else if level == 6 {
        b'&'
    } else if level == 7 {
        b'#'
    } else if level == 8 {
        b'%'
    } else {
        b'@'
    }
}

fn draw(radius: i64) {
    let mut y = -radius;
    while y <= radius {
        let mut x = -2 * radius;
        while x <= 2 * radius {
            // The square of the third side, in units of half a character's height.
            let depth = 4 * radius * radius - x * x - 4 * y * y;
            if depth < 0 {
                put(b' ');
            } else {
                let z = square_root(depth as u64) as i64;
                // The light is the vector -30, -30, 50, whose length squared is 4300.
                let light = -30 * x - 30 * 2 * y + 50 * z;
                put(shade(if light > 0 { light * light * 10 / (4300 * 4 * radius * radius + 1) } else { 0 }));
            }
            x += 1;
        }
        line();
        y += 1;
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    draw(20);
    draw(10);
    0
}
