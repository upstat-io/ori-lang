//! Mistakes of every kind in one program. One in the types does not hide those in other functions, but every mistake hides
//! what is only worth a warning.
#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

unsafe fn careful(value: i32) -> i32 {
    value
}

fn never_called() -> i32 {
    let x: i32;
    careful(x)
}

fn wrong_type() -> i32 {
    let x: i32;
    careful(x);
    true
}

fn unknown_type(a: Missing) -> i32 {
    let x: i32;
    x
}

fn calls_both() -> i32 {
    wrong_type() + unknown_type(1)
}

fn twice() {
    let x = 1;
    x = 2;
    careful(3);
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let x: i32;
    x
}
