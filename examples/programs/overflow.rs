#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut n: u8 = 1;
    while n > 0 {
        n *= 2;
    }
    n as i32
}
