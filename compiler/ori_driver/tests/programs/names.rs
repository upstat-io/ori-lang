//! Functions under names that the program chooses, and declarations that do not agree with each other.
#![no_std]
#![no_main]
#![allow(clashing_extern_declarations)]

mod shared;

use shared::{line, show};

mod signed {
    unsafe extern "C" {
        #[link_name = "abs"]
        pub safe fn magnitude(of: i32) -> i32;
        // With this character in front, a name is taken as it is. Tools that write declarations put it everywhere.
        #[link_name = "\u{1}labs"]
        pub safe fn long_magnitude(of: i64) -> i64;
    }
}

mod unsigned {
    unsafe extern "C" {
        #[link_name = "abs"]
        pub safe fn magnitude(of: u32) -> u32;
        // This one is below, and gives something.
        pub safe fn noted(of: u8);
    }
}

#[unsafe(no_mangle)]
extern "C" fn noted(of: i32) -> i32 {
    show(of as i64);
    of + 1
}

#[unsafe(export_name = "\u{1}under another name")]
extern "C" fn renamed(of: i32) -> i32 {
    noted(of) * 2
}

mod elsewhere {
    unsafe extern "C" {
        #[link_name = "\u{1}under another name"]
        pub safe fn renamed(of: i32) -> i32;
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(signed::magnitude(-3) as i64);
    show(unsigned::magnitude(4) as i64);
    show(signed::magnitude(5) as i64 + unsigned::magnitude(6) as i64);
    show(signed::long_magnitude(-1 << 40));
    unsigned::noted(7);
    show(noted(8) as i64);
    show((renamed(9) + elsewhere::renamed(10)) as i64);
    line();
    0
}
