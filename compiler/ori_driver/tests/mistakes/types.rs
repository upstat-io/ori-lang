//! What the type checker and name resolution find.
#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn wrong_type() -> i32 {
    let x: u8 = 300;
    let y: bool = 1;
    x
}

fn unknown_name() {
    undefined(missing);
}

fn wrong_count(a: i32) {
    wrong_count();
    wrong_count(1, 2);
    wrong_count(true);
}

fn mixed(a: i32, b: i64) -> i64 {
    a + b
}

fn no_value() -> i32 {
    1;
}

fn condition(a: i32) {
    if a {}
    while a {}
}

fn no_type() {
    let x;
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    wrong_type()
}
