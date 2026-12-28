//! Implementations that do not fit their traits, and functions that use them all the same.
#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {
    fn abs(of: i32) -> i32;
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

trait Shape {
    fn area(self) -> i32;
    fn name() -> u8;
    fn grown(self, by: i32) -> Self;
}

impl Shape for i32 {
    fn area(self) -> u8 {
        1
    }

    fn grown(self, by: i32) -> i32 {
        self + by
    }
}

impl Shape for u8 {
    fn area() -> i32 {
        1
    }

    fn name(self) -> u8 {
        b'u'
    }

    fn grown(self) -> u8 {
        self
    }
}

impl Shape for i64 {
    extern "C" fn area(self) -> i32 {
        1
    }

    unsafe fn name() -> u8 {
        b'i'
    }

    fn grown(self, by: i64) -> i64 {
        self + by
    }
}

impl Shape for u64 {
    fn area(self) -> i32 {
        1
    }

    fn name() -> u8 {
        b'U'
    }

    fn grown(self, by: i32) -> u64 {
        self + by as u64
    }

    fn unknown() {}
}

/// What else is wrong with these is found too.
fn without_a_value() -> i32 {
    let unset: i32;
    1i32.area() + <i32 as Shape>::name() as i32 + 1i32.grown(2) + unset
}

fn outside_of_unsafe() -> i32 {
    2u8.area() + <u8 as Shape>::name() as i32 + 2u8.grown(3) as i32 + abs(4)
}

fn set_again() -> i32 {
    let once = 3i64.area() + <i64 as Shape>::name() as i32;
    once = 3i64.grown(4) as i32;
    once
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    without_a_value() + outside_of_unsafe() + set_again() + 4u64.area() + 4u64.grown(1) as i32
}
