#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

fn half(n: i32) -> i32 {
    if n % 2 != 0 {
        panic!("{n} is odd");
    }
    n / 2
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    half(7)
}
