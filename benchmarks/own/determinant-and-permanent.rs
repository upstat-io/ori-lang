//! Determinants and permanents, from smaller ones along the first row that is left. A matrix has no memory of its own
//! here: a function gives its entries.
#![no_std]
#![no_main]

mod shared;

use shared::{line, say, signed};

fn entry(matrix: u32, row: i64, column: i64) -> i64 {
    if matrix == 0 {
        // 1 2 / 3 4
        1 + 2 * row + column
    } else if matrix == 1 {
        // 1 2 3 4 / 4 5 6 7 / 7 8 9 10 / 10 11 12 13
        1 + 3 * row + column
    } else if matrix == 2 {
        // 0 1 2 3 4 / 5 6 7 8 9 / and so on up to 24
        5 * row + column
    } else if matrix == 3 {
        // One in every row and column. The determinant is the sign of the order 1 3 0 2 4.
        (column == (2 * row + 1) % 5) as i64
    } else {
        // Numbers from -4 to 5 without a visible order.
        (row * row * 7 + column * column * 3 + row * column * 4 + 5 * row) % 11 % 10 - 4
    }
}

/// Of the columns, `used` holds those that rows further up have taken.
fn determinant(matrix: u32, size: i64, row: i64, used: u32) -> i64 {
    if row == size {
        return 1;
    }
    let mut sum = 0;
    let mut sign = 1;
    let mut column = 0;
    while column < size {
        if used >> column & 1 == 0 {
            let entry = entry(matrix, row, column);
            if entry != 0 {
                sum += sign * entry * determinant(matrix, size, row + 1, used | 1 << column);
            }
            sign = -sign;
        }
        column += 1;
    }
    sum
}

fn permanent(matrix: u32, size: i64, row: i64, used: u32) -> i64 {
    if row == size {
        return 1;
    }
    let mut sum = 0;
    let mut column = 0;
    while column < size {
        if used >> column & 1 == 0 {
            sum += entry(matrix, row, column) * permanent(matrix, size, row + 1, used | 1 << column);
        }
        column += 1;
    }
    sum
}

fn report(matrix: u32, size: i64) {
    signed(size);
    say!(' ' 'x' ' ');
    signed(size);
    say!(':' ' ');
    signed(determinant(matrix, size, 0, 0));
    say!(' ');
    signed(permanent(matrix, size, 0, 0));
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    report(0, 2);
    report(1, 4);
    report(2, 5);
    report(3, 5);
    report(4, 9);
    0
}
