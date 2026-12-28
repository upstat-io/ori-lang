//! A crate that others are to link.
#![no_std]
#![crate_type = "staticlib"] //~ crates that are not programs

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[unsafe(no_mangle)]
extern "C" fn half(of: i32) -> i32 {
    of >> 1
}
