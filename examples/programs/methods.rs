#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

trait Digits {
    fn digits(self) -> i32;
}

impl Digits for u32 {
    fn digits(self) -> i32 {
        if self < 10 {
            return 1;
        }
        1 + (self / 10).digits()
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    1_000_000_u32.digits()
}
