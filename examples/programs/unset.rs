#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let answer: i32;
    if 6 * 7 == 42 {
        answer = 42;
    }
    answer
}
