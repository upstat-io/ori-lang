//! Draws the dragon curve of 1,024 steps. Which way it turns after a step follows from the step's number, so the curve
//! is followed anew for every place of the picture instead of being kept.
#![no_std]
#![no_main]

mod shared;

use shared::{line, put};

fn step_right(direction: u32) -> i32 {
    if direction == 0 {
        1
    } else if direction == 2 {
        -1
    } else {
        0
    }
}

fn step_down(direction: u32) -> i32 {
    step_right((direction + 3) % 4)
}

/// To the left if the bit above the lowest one of the step's number is set, else to the right.
fn turned(direction: u32, step: u32) -> u32 {
    let above = (step & !(step - 1)) << 1;
    if step & above == 0 { (direction + 1) % 4 } else { (direction + 3) % 4 }
}

/// Whether the curve goes along the line between two neighbouring points. `x` and `y` are the sums of their places.
fn passes(steps: u32, x: i32, y: i32) -> bool {
    let mut right = 0;
    let mut down = 0;
    let mut direction = 0;
    let mut step = 1;
    while step <= steps {
        let next_right = right + step_right(direction);
        let next_down = down + step_down(direction);
        if right + next_right == x && down + next_down == y {
            return true;
        }
        right = next_right;
        down = next_down;
        direction = turned(direction, step);
        step += 1;
    }
    false
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let steps = 1024;
    let mut left = 0;
    let mut right = 0;
    let mut top = 0;
    let mut bottom = 0;
    let mut x = 0;
    let mut y = 0;
    let mut direction = 0;
    let mut step = 1;
    while step <= steps {
        x += step_right(direction);
        y += step_down(direction);
        direction = turned(direction, step);
        left = if x < left { x } else { left };
        right = if x > right { x } else { right };
        top = if y < top { y } else { top };
        bottom = if y > bottom { y } else { bottom };
        step += 1;
    }
    // A row of the picture shows the lines that go down to these points, and those from left to right between them.
    y = top;
    while y <= bottom {
        x = left;
        while x <= right {
            put(if passes(steps, 2 * x, 2 * y - 1) { b'|' } else { b' ' });
            put(if passes(steps, 2 * x + 1, 2 * y) { b'_' } else { b' ' });
            x += 1;
        }
        line();
        y += 1;
    }
    0
}
