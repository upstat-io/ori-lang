//! Functions that keep the type of their result to themselves.
#![no_std]
#![no_main]
#![allow(unused)]

#[link(name = "c")]
unsafe extern "C" {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

async fn later() {} //~ `async` functions

async fn number() -> u8 { //~ `async` functions
    3
}

fn some_number() -> impl Copy { //~ `impl Trait` as a result
    3u8
}

/// The front end goes on behind them.
fn after() -> i32 {
    let text = "text"; //~ strings
    1
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
