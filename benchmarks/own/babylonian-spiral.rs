//! A path between points with whole numbers in which every step is as little longer than the one before it as can be,
//! and among the steps of that length turns right by the smallest angle. The first forty points, and the 10,000th.
#![no_std]
#![no_main]

mod shared;

use shared::{line, put, signed, space};

/// Below zero if the second arrow points further to the right than the first, by less than half a turn.
fn cross(ax: i64, ay: i64, bx: i64, by: i64) -> i64 {
    ax * by - ay * bx
}

/// Sorts arrows by how far one has to turn right to get to them: 0 for less than half a turn, 1 for half a turn, 2 for
/// more, and 3 for a whole turn, which is not allowed.
fn part_of_turn(ax: i64, ay: i64, bx: i64, by: i64) -> u32 {
    let cross = cross(ax, ay, bx, by);
    if cross < 0 {
        0
    } else if cross > 0 {
        2
    } else if ax * bx + ay * by < 0 {
        1
    } else {
        3
    }
}

fn show(x: i64, y: i64) {
    put(b'(');
    signed(x);
    put(b',');
    signed(y);
    put(b')');
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut x = 0;
    let mut y = 1;
    let mut step_x = 0;
    let mut step_y = 1;
    let mut square = 1;
    show(0, 0);
    space();
    show(x, y);
    space();
    let mut points = 2;
    while points < 10_000 {
        square += 1;
        let mut best_x = 0;
        let mut best_y = 0;
        let mut best_part = 3;
        // All pairs whose squares add up to this one: one number goes up while the other goes down.
        let mut a = 0;
        let mut b = 0;
        while (b + 1) * (b + 1) <= square {
            b += 1;
        }
        while b >= 0 {
            let sum = a * a + b * b;
            if sum == square {
                let mut signs = 0;
                while signs < 4 {
                    let to_x = if signs & 1 == 0 { a } else { -a };
                    let to_y = if signs & 2 == 0 { b } else { -b };
                    let part = part_of_turn(step_x, step_y, to_x, to_y);
                    if part < best_part || part == best_part && part < 3 && cross(best_x, best_y, to_x, to_y) > 0 {
                        best_x = to_x;
                        best_y = to_y;
                        best_part = part;
                    }
                    signs += 1;
                }
            }
            if sum <= square {
                a += 1;
            } else {
                b -= 1;
            }
        }
        if best_part == 3 {
            continue;
        }
        step_x = best_x;
        step_y = best_y;
        x += step_x;
        y += step_y;
        points += 1;
        if points <= 40 {
            show(x, y);
            if points % 10 == 0 {
                line();
            } else {
                space();
            }
        }
    }
    show(x, y);
    line();
    0
}
