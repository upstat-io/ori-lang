//! Variables without `mut` that are given a second value.
#![no_std]
#![no_main]
#![allow(unused)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn takes(_: i32) -> bool {
    true
}

fn at_once() {
    let x = 1;
    x = 2;
}

fn with_a_type() {
    let x: i32 = 1;
    takes(x);
    x = 2;
}

fn later() {
    let x;
    x = 1;
    takes(x);
    x = 2;
}

fn three_times() {
    let x = 1;
    x = 2;
    x = 3;
    x = 4;
}

fn argument(a: i32, mut b: i32, c: bool) {
    a = 2;
    b = 3;
    if c {
        a = 4;
    }
    c = false;
}

fn in_a_loop() {
    let x;
    loop {
        x = 1;
    }
}

fn in_a_loop_after_a_break(c: bool) {
    let x: i32;
    loop {
        if c {
            break;
        }
        x = 1;
    }
}

fn in_a_while(mut n: i32) {
    let x;
    while n > 0 {
        x = n;
        n -= 1;
    }
}

fn on_one_way(c: bool) {
    let x;
    if c {
        x = 1;
    }
    x = 2;
}

fn on_both_ways(c: bool) {
    let x;
    if c {
        x = 1;
    } else {
        x = 2;
    }
    x = 3;
}

fn operators() {
    let a = 1;
    a += 1;
    let b = 1;
    b -= 1;
    let c = 1;
    c <<= 1;
    let d = true;
    d &= false;
}

fn every_round_anew() {
    loop {
        let x = 1;
        x = 2;
        let y;
        y = 1;
    }
}

fn in_a_condition(c: bool) {
    let x;
    if {
        x = 1;
        c
    } {
        x = 2;
    }
}

fn after_leaving(c: bool) {
    let x;
    if c {
        x = 1;
        return;
    }
    x = 2;
    x = 3;
}

fn shadowed() {
    let x = 1;
    let x = x + 1;
    x = 3;
    {
        let mut x = 4;
        x = 5;
    }
}

macro_rules! set {
    ($name:ident) => {
        $name = 1;
    };
}

macro_rules! whole {
    () => {
        let inner = 1;
        inner = 2;
    };
}

fn in_macros() {
    let x = 0;
    set!(x);
    whole!();
}

fn both_mistakes(c: bool) -> i32 {
    let x: i32;
    if c {
        x = 1;
    }
    takes(x);
    x = 2;
    x
}

fn both_mistakes_at_once(a: i32) -> i32 {
    let x;
    a = x;
    1
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
