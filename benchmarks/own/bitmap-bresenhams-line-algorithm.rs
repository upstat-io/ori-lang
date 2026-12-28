//! Lines on a grid by Bresenham's algorithm: a star, and all lines from the middle of a square of 1,025 by 1,025 points
//! to its border, of which the points are counted and added up. A row of the picture is a word with a bit for each point.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, space};

fn distance(a: i32, b: i32) -> i32 {
    if a < b { b - a } else { a - b }
}

/// Goes through all points of a line and does something with each of them.
macro_rules! for_points {
    ($x0:expr, $y0:expr, $x1:expr, $y1:expr, $x:ident $y:ident => $do:block) => {
        let mut $x: i32 = $x0;
        let mut $y: i32 = $y0;
        let width = distance($x0, $x1);
        let height = -distance($y0, $y1);
        let step_x = if $x0 < $x1 { 1 } else { -1 };
        let step_y = if $y0 < $y1 { 1 } else { -1 };
        let mut error = width + height;
        loop {
            $do
            if $x == $x1 && $y == $y1 {
                break;
            }
            let twice = 2 * error;
            if twice >= height {
                error += height;
                $x += step_x;
            }
            if twice <= width {
                error += width;
                $y += step_y;
            }
        }
    };
}

/// The points of a line that lie in this row.
fn in_row(row: i32, x0: i32, y0: i32, x1: i32, y1: i32) -> u64 {
    let mut points = 0;
    for_points!(x0, y0, x1, y1, x y => {
        if y == row {
            points |= 1 << x;
        }
    });
    points
}

/// The points of a line, and the sum of their places, in one number.
fn measure(x0: i32, y0: i32, x1: i32, y1: i32) -> u64 {
    let mut points = 0;
    let mut sum = 0;
    for_points!(x0, y0, x1, y1, x y => {
        points += 1;
        sum += (3 * x + 5 * y) as u64;
    });
    points << 40 | sum
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut row = 0;
    while row <= 20 {
        let points = in_row(row, 20, 0, 32, 20)
            | in_row(row, 32, 20, 0, 8)
            | in_row(row, 0, 8, 40, 8)
            | in_row(row, 40, 8, 8, 20)
            | in_row(row, 8, 20, 20, 0);
        let mut x = 0;
        while x <= 40 {
            put(if points >> x & 1 == 1 { b'#' } else { b'.' });
            x += 1;
        }
        line();
        row += 1;
    }
    let mut points = 0;
    let mut sum = 0;
    let mut place = 0;
    while place < 1024 {
        let measured = measure(512, 512, place, 0)
            + measure(512, 512, 1024, place)
            + measure(512, 512, 1024 - place, 1024)
            + measure(512, 512, 0, 1024 - place);
        points += measured >> 40;
        sum += measured & 0xff_ffff_ffff;
        place += 1;
    }
    number(points);
    space();
    number(sum);
    line();
    0
}
