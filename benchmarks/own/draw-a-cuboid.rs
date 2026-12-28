//! Draws a box of 2 by 3 by 4 in characters, seen from the front, from above and from the right.
#![no_std]
#![no_main]

mod shared;

use shared::{line, put};

/// The character at a place, counted from the lower left corner at the front. The depth goes up and to the right.
fn at(x: i32, y: i32, width: i32, height: i32, depth: i32) -> u8 {
    // How far a place is behind the front, on the upper and on the right side.
    let above = y - height;
    let beside = x - width;
    if x < 0 || y < 0 || above > depth || beside > depth || above > 0 && x < above || beside > 0 && y < beside {
        return b' ';
    }
    if above <= 0 && beside <= 0 {
        let corner_x = x == 0 || x == width;
        let corner_y = y == 0 || y == height;
        return if corner_x && corner_y {
            b'+'
        } else if corner_x {
            b'|'
        } else if corner_y {
            b'-'
        } else {
            b' '
        };
    }
    if above > 0 && x - above <= width {
        let edge = x == above || x - above == width;
        return if above == depth {
            if edge { b'+' } else { b'-' }
        } else if edge {
            b'/'
        } else {
            b' '
        };
    }
    if beside > 0 && y - beside <= height {
        let edge = y == beside || y - beside == height;
        return if beside == depth {
            if edge { b'+' } else { b'|' }
        } else if edge {
            b'/'
        } else {
            b' '
        };
    }
    b' '
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let width = 4 * 6;
    let height = 3 * 3;
    let depth = 2 * 3;
    let mut y = height + depth;
    while y >= 0 {
        let mut x = 0;
        while x <= width + depth {
            put(at(x, y, width, height, depth));
            x += 1;
        }
        line();
        y -= 1;
    }
    0
}
