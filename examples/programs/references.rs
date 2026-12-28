#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

fn double(n: &mut i32) {
    *n *= 2;
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut n = 21;
    double(&mut n);
    n
}
