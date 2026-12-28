#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

/// The least common multiple of 2 to 6.
#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut n = 0;
    'next: loop {
        n += 1;
        let mut divisor = 2;
        while divisor <= 6 {
            if n % divisor != 0 {
                continue 'next;
            }
            divisor += 1;
        }
        break n;
    }
}
