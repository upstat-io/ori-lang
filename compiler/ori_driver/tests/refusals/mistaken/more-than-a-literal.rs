//! Constants that end in a literal, behind something that is wrong.
#![no_std]
#![no_main]
#![allow(unused)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

enum Pattern {
    Zero = { let 0 = 0; 0 }, //~ constants that have to be computed
}

enum Call {
    One = { unsafe_one(); 1 }, //~ constants that have to be computed
}

const unsafe fn unsafe_one() {}

type Endless = [u8; { loop {} 4 }]; //~ constants that have to be computed
