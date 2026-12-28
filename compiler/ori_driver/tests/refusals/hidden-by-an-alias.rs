//! A type that has a name and that only the body of a function tells.
#![no_std]
#![no_main]
#![feature(type_alias_impl_trait)]
#![allow(unused)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

type Hidden = impl Copy;

#[define_opaque(Hidden)]
fn gives() -> Hidden { //~ `impl Trait` in the alias of a type
    3u8
}

type Taken = impl Copy;

#[define_opaque(Taken)]
fn takes(of: Taken) { //~ `impl Trait` in the alias of a type
    let known: u16 = of;
}

fn hands_on(of: *const Taken) -> *const Taken {
    of
}

trait Twice<T> {
    fn twice(of: u8) -> u8;
}

/// What the linker would call this one depends on the hidden type.
impl Twice<Hidden> for u8 {
    fn twice(of: u8) -> u8 {
        of * 2
    }
}
