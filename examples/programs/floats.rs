#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let radius: f64 = 3.0;
    (3.14 * radius * radius) as i32
}
