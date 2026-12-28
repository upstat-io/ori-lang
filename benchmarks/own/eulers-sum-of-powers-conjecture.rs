//! Four fifth powers whose sum is a fifth power, which nobody expected to exist: the first of them with numbers below
//! 250, found by trying all.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say};

fn fifth_power(value: u64) -> u64 {
    value * value * value * value * value
}

fn term(value: u64) {
    number(value);
    say!('^' '5');
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut a = 1;
    'search: while a < 247 {
        let sum_a = fifth_power(a);
        let mut b = a + 1;
        while b < 248 {
            let sum_b = sum_a + fifth_power(b);
            let mut c = b + 1;
            while c < 249 {
                let sum_c = sum_b + fifth_power(c);
                let mut d = c + 1;
                // The root only grows with the last number, so it never has to go back.
                let mut root = d;
                let mut power = fifth_power(root);
                while d < 250 {
                    let sum = sum_c + fifth_power(d);
                    while power < sum {
                        root += 1;
                        power = fifth_power(root);
                    }
                    if root >= 250 {
                        break;
                    }
                    if power == sum {
                        term(a);
                        say!(' ' '+' ' ');
                        term(b);
                        say!(' ' '+' ' ');
                        term(c);
                        say!(' ' '+' ' ');
                        term(d);
                        say!(' ' '=' ' ');
                        term(root);
                        line();
                        break 'search;
                    }
                    d += 1;
                }
                c += 1;
            }
            b += 1;
        }
        a += 1;
    }
    0
}
