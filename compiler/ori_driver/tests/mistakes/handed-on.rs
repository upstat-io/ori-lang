//! Functions whose body only hands the call on. The compiler writes it, so nobody can put `unsafe` into it.
#![no_std]
#![no_main]
#![feature(fn_delegation)]
#![allow(incomplete_features)]
#![deny(unsafe_op_in_unsafe_fn)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

mod elsewhere {
    #[link(name = "c")]
    unsafe extern "C" {
        pub unsafe fn abs(of: i32) -> i32;
        pub safe fn labs(of: i64) -> i64;
    }
}

reuse elsewhere::{abs, labs};

unsafe fn by_hand(of: i32) -> i32 {
    elsewhere::abs(of)
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    abs(1) + labs(2) as i32 + unsafe { by_hand(3) }
}
