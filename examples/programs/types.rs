#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

fn double(n: i32) -> i32 {
    n * 2
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let wide: i64 = 21;
    double(wide)
}
