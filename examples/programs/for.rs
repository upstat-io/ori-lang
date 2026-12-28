#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut sum = 0;
    for n in 1..10 {
        sum += n;
    }
    sum
}
