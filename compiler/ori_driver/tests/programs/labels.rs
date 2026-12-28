//! Jumps to a label, in functions where nothing in front of it has a name.
#![no_std]
#![no_main]

mod shared;

use shared::{line, show};

fn out_of_a_loop() -> i32 {
    'only: loop {
        break 'only 5;
    }
}

fn out_of_two_loops() {
    'outer: loop {
        loop {
            break 'outer;
        }
    }
}

fn out_of_a_block() -> i32 {
    'block: {
        if true {
            break 'block 7;
        }
        8
    }
}

macro_rules! leave {
    ($label:lifetime with $value:expr) => {
        'inner: loop {
            loop {
                if $value == 1 {
                    break 'inner;
                }
                break $label $value;
            }
        }
    };
}

fn out_of_a_macro(of: i32) -> i32 {
    'inner: {
        leave!('inner with of);
        9
    }
}

fn on_with_the_next(limit: i32) -> i32 {
    let mut sum = 0;
    let mut at = 0;
    'rows: while at < limit {
        at += 1;
        let mut column = 0;
        while column < at {
            column += 1;
            if column == 3 {
                continue 'rows;
            }
            sum += column;
        }
        sum += 100;
    }
    sum
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(out_of_a_loop() as i64);
    out_of_two_loops();
    show(out_of_a_block() as i64);
    show(out_of_a_macro(1) as i64);
    show(out_of_a_macro(2) as i64);
    show(on_with_the_next(5) as i64);
    line();
    0
}
