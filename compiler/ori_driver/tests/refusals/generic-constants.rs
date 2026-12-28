//! Constants in types that are worked out from a parameter. The front end compares them by how they are written.
#![no_std]
#![no_main]
#![feature(generic_const_exprs)]
#![allow(incomplete_features, unused)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

struct Twice<const N: usize>([u8; N * 2]) //~ constants that have to be computed
where
    [u8; N * 2]:; //~ constants that have to be computed

trait Sized {
    const SIZE: usize;

    type Bytes;
}

impl Sized for () {
    const SIZE: usize = 4; //~ constants

    type Bytes = [u8; Self::SIZE]; //~ constants that have to be computed
}

fn plain() -> i32 {
    1
}
