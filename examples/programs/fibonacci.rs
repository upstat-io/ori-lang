#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

fn fibonacci(mut n: u32) -> u32 {
    let mut a = 0;
    let mut b = 1;
    while n > 0 {
        let next = a + b;
        a = b;
        b = next;
        n -= 1;
    }
    a
}

#[unsafe(no_mangle)]
extern "C" fn main() -> u32 {
    fibonacci(8)
}
