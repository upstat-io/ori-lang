//! Functions that cannot be compiled by themselves, or not in this way.
#![no_std]
#![no_main]
#![allow(dead_code, unused_variables)]

#[link(name = "c")]
unsafe extern "C" {
    safe fn abs(of: i32) -> i32;
    fn printf(format: usize, ...) -> i32;
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

trait Named<'a> {
    fn name(self) -> i32;

    fn length() -> i32 { //~ methods with a body in a trait
        5
    }

    fn changed(self) -> Self //~ methods with a body in a trait
    where
        Self: Sized,
    {
        self
    }
}

impl Named<'_> for u8 {
    fn name(self) -> i32 {
        1
    }

    fn length() -> i32 {
        6
    }
}

/// Nobody can call it, since the bound does not hold. As it depends on a lifetime, rustc only says so to its callers.
fn bound<'a>(of: u32) -> i32 //~ functions with bounds that can never hold
where
    u32: Named<'a>,
{
    of.name()
}

fn generic<T: Copy>(of: T) -> T { //~ generic functions
    of
}

fn sized<const N: usize>() -> usize { //~ generic functions
    1
}

extern "sysv64" fn known(of: i32) -> i32 {
    of
}

extern "win64" fn foreign(of: i32) -> i32 { //~ the calling convention "win64"
    of
}

fn calls() -> i32 {
    let called: fn(i32) -> i32 = known_too; //~ function pointers
    <u8 as Named>::length() + 1u8.name() + abs(-1)
}

fn known_too(of: i32) -> i32 {
    known(of)
}

fn other_crates(of: u32) -> u32 {
    of.count_ones() //~ functions of other crates, such as `core::num::<impl u32>::count_ones`
}

#[unsafe(no_mangle)]
extern "C" fn _end(of: i32) -> i32 { //~ functions with the name `_end`, which the linker uses itself,
    of
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    calls()
}
