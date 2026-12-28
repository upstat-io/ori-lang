#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let large: u64 = 1 << 40;
    let small = (large >> 37) as u8;
    let less: i16 = -7 / 2;
    (small | 0b0011) as i32 - less as i32
}
