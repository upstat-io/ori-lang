#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

macro_rules! sum {
    () => { 0 };
    ($first:expr $(, $rest:expr)*) => {
        $first + sum!($($rest),*)
    };
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    sum!(20, 10, 9, 3)
}
