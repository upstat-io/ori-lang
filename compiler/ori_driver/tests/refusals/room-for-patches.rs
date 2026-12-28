//! Functions with room for code that is written into them while the program runs.
#![feature(patchable_function_entry)]
#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[patchable_function_entry(prefix_nops = 2, entry_nops = 4)]
fn patched() -> i32 { //~ `#[patchable_function_entry]`
    1
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    patched()
}
