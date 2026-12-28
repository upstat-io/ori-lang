//! Circles on a grid with nothing but sums: two of them around the same point, and the number of points of all circles
//! with a radius of up to 3,000. A row of the picture is a word with a bit for each point.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put};

/// The points of a circle in the row that is this far from the middle, which is bit 32.
fn in_row(row: i32, radius: i32) -> u64 {
    let mut points = 0;
    let mut x = 0;
    let mut y = radius;
    let mut error = 1 - radius;
    while x <= y {
        // Each point stands for eight, of which two or four may lie in the row.
        if y == row || y == -row {
            points |= 1 << (32 + x) | 1 << (32 - x);
        }
        if x == row || x == -row {
            points |= 1 << (32 + y) | 1 << (32 - y);
        }
        if error < 0 {
            error += 2 * x + 3;
        } else {
            error += 2 * (x - y) + 5;
            y -= 1;
        }
        x += 1;
    }
    points
}

fn count(radius: i32) -> u64 {
    let mut points = 0;
    let mut x = 0;
    let mut y = radius;
    let mut error = 1 - radius;
    while x <= y {
        // On an axis and on a diagonal the eight points are only four.
        points += if x == 0 || x == y { 4 } else { 8 };
        if error < 0 {
            error += 2 * x + 3;
        } else {
            error += 2 * (x - y) + 5;
            y -= 1;
        }
        x += 1;
    }
    points
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut row = -15;
    while row <= 15 {
        let points = in_row(row, 15) | in_row(row, 8);
        let mut place = 17;
        while place <= 47 {
            put(if points >> place & 1 == 1 { b'#' } else { b'.' });
            place += 1;
        }
        line();
        row += 1;
    }
    let mut points = 0;
    let mut radius = 1;
    while radius <= 3000 {
        points += count(radius);
        radius += 1;
    }
    number(points);
    line();
    0
}
