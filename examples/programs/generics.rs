#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

fn max<T: PartialOrd>(a: T, b: T) -> T {
    if a > b { a } else { b }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    max(3, 4) + max('a', 'b') as i32
}
