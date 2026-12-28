#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

fn factorial(n: i32) -> i32 {
    if n == 0 {
        return 1;
    }
    n * factorial(n - 1)
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    factorial(5)
}
