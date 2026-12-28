//! Macros that nobody knows, that are called too early, or whose name can mean more than one.
#![no_std]
#![no_main]
// Where a name can mean more than one macro, each compiler has its own idea of which one is used.
#![allow(unused_macros)]

#[link(name = "c")]
unsafe extern "C" {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

macro_rules! define {
    ($name:ident = $value:expr) => {
        macro_rules! $name {
            () => { $value };
        }
    };
}

fn unknown() -> i32 {
    nobody_knows!(1)
}

fn too_early() -> i32 {
    let early = late!();
    define!(late = 2);
    early + late!()
}

fn elsewhere() -> i32 {
    late!()
}

define!(one_of_two = 3);
macro_rules! one_of_two {
    () => { 4 };
}
define!(one_of_two = 5);

fn unclear() -> i32 {
    one_of_two!()
}

define!(in_a_result = one_of_three!());

fn unknown_in_a_result() -> i32 {
    in_a_result!()
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    unknown() + too_early() + elsewhere() + unclear() + unknown_in_a_result()
}
