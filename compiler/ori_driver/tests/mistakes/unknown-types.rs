//! Types that do not exist, in the head of an implementation and in what its methods take and give.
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
    fn name(self) -> u8;
}

impl Shape for i32 {
    fn area(self) -> Area {
        1
    }

    fn name(self) -> u8 {
        b'i'
    }
}

impl Shape for Self {
    fn area(self) -> i32 {
        1
    }

    fn name(self) -> u8 {
        b's'
    }
}

struct Tool;

impl Tol {
    fn length() -> i32 {
        1
    }
}

impl Tool {
    fn length(of: Lenght) -> i32 {
        1
    }
}

fn takes(of: Unheard, more: i32) -> i32 {
    more
}

fn uses() -> i32 {
    let unset: i32;
    1i32.area() + 1i32.name() as i32 + unset
}

fn uses_more() -> i32 {
    abs(1)
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    uses() + uses_more()
}
