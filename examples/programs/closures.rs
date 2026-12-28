#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let offset = 40;
    let shifted = |n: i32| n + offset;
    shifted(2)
}
