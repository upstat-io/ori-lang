//! Solves four equations with four unknowns by Cramer's rule: each unknown is a quotient of two determinants. Then
//! makes 100,000 such systems from solutions it knows, and counts how many it gets right.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, say, signed, space};

fn determinant_2(a: i64, b: i64, c: i64, d: i64) -> i64 {
    a * d - b * c
}

fn determinant_3(a: i64, b: i64, c: i64, d: i64, e: i64, f: i64, g: i64, h: i64, i: i64) -> i64 {
    a * determinant_2(e, f, h, i) - b * determinant_2(d, f, g, i) + c * determinant_2(d, e, g, h)
}

fn determinant_4(
    a: i64,
    b: i64,
    c: i64,
    d: i64,
    e: i64,
    f: i64,
    g: i64,
    h: i64,
    i: i64,
    j: i64,
    k: i64,
    l: i64,
    m: i64,
    n: i64,
    o: i64,
    p: i64,
) -> i64 {
    a * determinant_3(f, g, h, j, k, l, n, o, p) - b * determinant_3(e, g, h, i, k, l, m, o, p)
        + c * determinant_3(e, f, h, i, j, l, m, n, p)
        - d * determinant_3(e, f, g, i, j, k, m, n, o)
}

/// Writes a solution as a whole number, or as a fraction if it is none.
fn show(numerator: i64, denominator: i64) {
    if numerator % denominator == 0 {
        signed(numerator / denominator);
    } else {
        signed(numerator);
        put(b'/');
        signed(denominator);
    }
    space();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    // 2w - x + 5y + z = -3, 3w + 2x + 2y - 6z = -32, w + 3x + 3y - z = -47, 5w - 2x - 3y + 3z = 49
    let all = determinant_4(2, -1, 5, 1, 3, 2, 2, -6, 1, 3, 3, -1, 5, -2, -3, 3);
    show(determinant_4(-3, -1, 5, 1, -32, 2, 2, -6, -47, 3, 3, -1, 49, -2, -3, 3), all);
    show(determinant_4(2, -3, 5, 1, 3, -32, 2, -6, 1, -47, 3, -1, 5, 49, -3, 3), all);
    show(determinant_4(2, -1, -3, 1, 3, 2, -32, -6, 1, 3, -47, -1, 5, -2, 49, 3), all);
    show(determinant_4(2, -1, 5, -3, 3, 2, 2, -32, 1, 3, 3, -47, 5, -2, -3, 49), all);
    line();

    let mut state: u64 = 1;
    let mut right = 0;
    let mut without_one = 0;
    let mut round = 0;
    while round < 100_000 {
        /// The next number from -50 to 49 of a simple generator.
        macro_rules! any {
            () => {{
                state = state * 16_807 % 0x7fff_ffff;
                (state >> 8) as i64 % 100 - 50
            }};
        }
        let a = any!();
        let b = any!();
        let c = any!();
        let d = any!();
        let e = any!();
        let f = any!();
        let g = any!();
        let h = any!();
        let i = any!();
        let j = any!();
        let k = any!();
        let l = any!();
        let m = any!();
        let n = any!();
        let o = any!();
        let p = any!();
        let w = any!();
        let x = any!();
        let y = any!();
        let z = any!();
        let first = a * w + b * x + c * y + d * z;
        let second = e * w + f * x + g * y + h * z;
        let third = i * w + j * x + k * y + l * z;
        let fourth = m * w + n * x + o * y + p * z;
        let all = determinant_4(a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p);
        if all == 0 {
            without_one += 1;
        } else if determinant_4(first, b, c, d, second, f, g, h, third, j, k, l, fourth, n, o, p) == w * all
            && determinant_4(a, first, c, d, e, second, g, h, i, third, k, l, m, fourth, o, p) == x * all
            && determinant_4(a, b, first, d, e, f, second, h, i, j, third, l, m, n, fourth, p) == y * all
            && determinant_4(a, b, c, first, e, f, g, second, i, j, k, third, m, n, o, fourth) == z * all
        {
            right += 1;
        }
        round += 1;
    }
    number(right);
    say!(' ' 'r' 'i' 'g' 'h' 't' ',' ' ');
    number(without_one);
    say!(' ' 'w' 'i' 't' 'h' 'o' 'u' 't' ' ' 'a' ' ' 's' 'o' 'l' 'u' 't' 'i' 'o' 'n');
    line();
    0
}
