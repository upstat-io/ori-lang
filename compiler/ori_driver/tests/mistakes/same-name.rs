//! Two functions that the linker could not tell apart.
#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[unsafe(no_mangle)]
extern "C" fn called() -> i32 {
    1
}

mod below {
    #[unsafe(export_name = "called")]
    pub extern "C" fn under_another_name() -> i32 {
        2
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    called() + below::under_another_name()
}
