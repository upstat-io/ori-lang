//! What a `macro` writes means what it does at the place of the macro, not where it is called.
#![no_std]
#![no_main]
#![feature(decl_macro)]
#![allow(unused)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

mod known {
    pub trait Doubled {
        fn doubled(self) -> i32;
        fn of_nothing() -> i32;
    }

    impl Doubled for i32 {
        fn doubled(self) -> i32 {
            self * 2
        }

        fn of_nothing() -> i32 {
            0
        }
    }
}

mod with_the_trait {
    use crate::known::*;

    pub macro double($number:expr) {
        $number.doubled()
    }

    pub macro nothing() {
        i32::of_nothing()
    }

    fn calls_the_other() -> i32 {
        crate::without_the_trait::double!(1);
        crate::without_the_trait::nothing!();
        crate::without_the_trait::double!(2) + crate::without_the_trait::nothing!()
    }
}

mod without_the_trait {
    pub macro double($number:expr) {
        $number.doubled()
    }

    pub macro nothing() {
        i32::of_nothing()
    }

    fn calls_the_other() -> i32 {
        crate::with_the_trait::double!(1);
        crate::with_the_trait::nothing!();
        crate::with_the_trait::double!(2) + crate::with_the_trait::nothing!()
    }
}

macro hidden() {
    let inner = 5;
}

fn variables() -> i32 {
    hidden!();
    inner
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
