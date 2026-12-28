//! Variables that never have a value where they are read, but get one further on. ori says that no way there gives them
//! one. rustc says that some may, because it only looks at whole stretches of code without a branch.
#![no_std]
#![no_main]
#![allow(unused)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn takes_two(a: i32, b: i32) -> i32 {
    a + b
}

fn too_early() {
    let x: i32;
    let y = x;
    x = 1;
}

fn as_an_argument() {
    let x: i32;
    takes_two(x, {
        x = 1;
        2
    });
}

fn every_round_anew() {
    loop {
        let x: i32;
        takes_two(x, 1);
        x = 1;
    }
}

fn only_in_the_other_branch(c: bool) {
    let mut x: i32;
    if c {
        x = 2;
    } else {
        x ^= 4;
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
