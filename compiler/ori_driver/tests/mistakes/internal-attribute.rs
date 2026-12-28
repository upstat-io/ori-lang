//! An attribute that is only there for rustc itself, where it cannot be.
#![feature(rustc_attrs)]
#![allow(internal_features)]
#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

trait Named {
    fn name(self) -> i32;
}

impl Named for u32 {
    #[rustc_offload_kernel]
    fn name(self) -> i32 {
        1
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    2u32.name()
}
