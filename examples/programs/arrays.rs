#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let n = [2, 3, 5, 7];
    n[0] * n[1] + n[2] * n[3]
}
