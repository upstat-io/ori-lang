//! Calls that no rule fits, and rules that make something else than what is needed there.
#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

macro_rules! sum {
    ($one:expr) => { $one };
    ($one:expr, $($more:expr),+) => { $one + sum!($($more),+) };
}

macro_rules! unfinished {
    ($one:expr) => { $one + };
}

macro_rules! too_much {
    ($one:expr) => { $one; $one };
}

macro_rules! stops {
    ($what:ident) => { compile_error!(concat!("this is ", stringify!($what), " ", stringify!($crate::$what))) };
}

macro_rules! function {
    ($name:ident $body:tt) => { fn $name() -> i32 $body };
}

function!(without_a_body 1);

fn calls() {
    let _ = sum!(1, 2, 3);
    let _ = sum!(1, 2 3);
    let _ = sum!(1, sum!(+));
    let _ = unfinished!(4);
    let _ = too_much!(5);
    stops!(wrong);
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    calls();
    without_a_body()
}
