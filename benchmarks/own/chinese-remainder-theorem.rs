//! The smallest number that leaves given remainders when it is divided by three given numbers, or a remark that there is
//! none.
#![no_std]
#![no_main]

mod shared;

use shared::{line, say, signed};

/// The number between 0 and the modulus that gives 1 when it is multiplied by `value`, or 0 if there is none.
fn inverse(value: i64, modulus: i64) -> i64 {
    let mut a = value % modulus;
    let mut b = modulus;
    let mut x = 1;
    let mut y = 0;
    while a > 1 {
        if b == 0 {
            return 0;
        }
        let quotient = a / b;
        let rest = a % b;
        a = b;
        b = rest;
        let next = x - quotient * y;
        x = y;
        y = next;
    }
    if a == 0 && modulus > 1 {
        0
    } else if x < 0 {
        x + modulus
    } else {
        x
    }
}

/// Gives -1 if there is no solution.
fn solve(n1: i64, a1: i64, n2: i64, a2: i64, n3: i64, a3: i64) -> i64 {
    let product = n1 * n2 * n3;
    let part1 = inverse(product / n1, n1);
    let part2 = inverse(product / n2, n2);
    let part3 = inverse(product / n3, n3);
    if part1 == 0 || part2 == 0 || part3 == 0 {
        return -1;
    }
    (a1 * part1 * (product / n1) + a2 * part2 * (product / n2) + a3 * part3 * (product / n3)) % product
}

fn report(n1: i64, a1: i64, n2: i64, a2: i64, n3: i64, a3: i64) {
    let solution = solve(n1, a1, n2, a2, n3, a3);
    if solution < 0 {
        say!('n' 'o' 'n' 'e');
    } else {
        signed(solution);
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    report(3, 2, 5, 3, 7, 2);
    report(11, 10, 12, 4, 13, 12);
    report(11, 10, 22, 4, 19, 9);
    report(1009, 1000, 1013, 999, 1019, 17);
    0
}
