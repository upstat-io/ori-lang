//! What only the standard library and the compiler itself may use.
#![no_std]
#![no_main]
#![feature(rustc_attrs)]
#![feature(staged_api)] //~ the feature `staged_api`
#![allow(internal_features, unused)]
#![unstable(feature = "own", issue = "none")]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[rustc_force_inline]
fn put_into_its_callers() {} //~ `#[rustc_force_inline]`

fn calls() {
    put_into_its_callers();
}
