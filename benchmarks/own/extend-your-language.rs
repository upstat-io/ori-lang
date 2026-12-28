//! A new kind of branch that looks at two conditions at once and has a block for each of the four cases, made with a
//! macro. Both conditions are looked at once and only once.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say};

macro_rules! if2 {
    ($first:expr, $second:expr; both $both:block first $only_first:block second $only_second:block neither $neither:block) => {{
        let first = $first;
        let second = $second;
        if first {
            if second { $both } else { $only_first }
        } else if second {
            $only_second
        } else {
            $neither
        }
    }};
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut value = 10;
    while value <= 15 {
        number(value);
        if2!(value % 2 == 0, value % 3 == 0;
            both {
                say!(' ' 'b' 'y' ' ' '2' ' ' 'a' 'n' 'd' ' ' '3');
            }
            first {
                say!(' ' 'b' 'y' ' ' '2');
            }
            second {
                say!(' ' 'b' 'y' ' ' '3');
            }
            neither {
                say!(' ' 'b' 'y' ' ' 'n' 'e' 'i' 't' 'h' 'e' 'r');
            }
        );
        line();
        value += 1;
    }
    // Like any other branch it has a value.
    let mut sum = 0;
    value = 0;
    while value < 1_000_000 {
        sum += if2!(value % 2 == 0, value % 3 == 0; both { 6 } first { 2 } second { 3 } neither { 1 });
        value += 1;
    }
    number(sum);
    line();
    0
}
