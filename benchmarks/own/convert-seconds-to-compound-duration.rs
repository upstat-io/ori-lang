//! A number of seconds as weeks, days, hours, minutes and seconds, without those that are zero.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say};

fn separate(shown: bool) {
    if shown {
        say!(',' ' ');
    }
}

fn show(seconds: u64) {
    let weeks = seconds / 604_800;
    let days = seconds / 86_400 % 7;
    let hours = seconds / 3600 % 24;
    let minutes = seconds / 60 % 60;
    let rest = seconds % 60;
    let mut shown = false;
    if weeks > 0 {
        number(weeks);
        say!(' ' 'w' 'k');
        shown = true;
    }
    if days > 0 {
        separate(shown);
        number(days);
        say!(' ' 'd');
        shown = true;
    }
    if hours > 0 {
        separate(shown);
        number(hours);
        say!(' ' 'h' 'r');
        shown = true;
    }
    if minutes > 0 {
        separate(shown);
        number(minutes);
        say!(' ' 'm' 'i' 'n');
        shown = true;
    }
    if rest > 0 {
        separate(shown);
        number(rest);
        say!(' ' 's' 'e' 'c');
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(7_259);
    show(86_400);
    show(6_000_000);
    show(1);
    show(694_861);
    0
}
