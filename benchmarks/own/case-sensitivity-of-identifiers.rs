//! Shows that names which differ only in upper and lower case are different names.
#![no_std]
#![no_main]

mod shared;

use shared::{line, say};

/// The names of the dogs are numbers here: 1 for Benjamin, 2 for Samba and 3 for Bernie.
fn name(which: u32) {
    if which == 1 {
        say!('B' 'e' 'n' 'j' 'a' 'm' 'i' 'n');
    } else if which == 2 {
        say!('S' 'a' 'm' 'b' 'a');
    } else {
        say!('B' 'e' 'r' 'n' 'i' 'e');
    }
}

#[unsafe(no_mangle)]
#[expect(non_snake_case, reason = "the names are what this is about")]
extern "C" fn main() -> i32 {
    let dog = 1;
    let Dog = 2;
    let DOG = 3;
    if dog == DOG {
        say!('T' 'h' 'e' 'r' 'e' ' ' 'i' 's' ' ' 'j' 'u' 's' 't' ' ' 'o' 'n' 'e' ' ' 'd' 'o' 'g' ' ' 'n' 'a' 'm' 'e' 'd' ' ');
    } else {
        say!('T' 'h' 'e' ' ' 't' 'h' 'r' 'e' 'e' ' ' 'd' 'o' 'g' 's' ' ' 'a' 'r' 'e' ' ' 'n' 'a' 'm' 'e' 'd' ' ');
        name(dog);
        say!(',' ' ');
        name(Dog);
        say!(' ' 'a' 'n' 'd' ' ');
    }
    name(DOG);
    say!('.');
    line();
    0
}
