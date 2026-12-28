//! A number without a type gets one from the operators around it. It shows where the number is too large for that type.
#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn on_the_right(byte: u8) -> u8 {
    byte + 300
}

fn on_the_left(byte: u8) -> u8 {
    301 + byte
}

fn two_of_them() -> u8 {
    302 + 1
}

fn two_of_them_the_other_way() -> u8 {
    1 + 303
}

fn inside(byte: u8) -> u8 {
    (1 + 304) * (305 - byte)
}

fn behind_a_sign(byte: i8) -> i8 {
    byte * -129 + -128 - -(129)
}

fn turned(byte: u8) -> u8 {
    !306 & byte | !307
}

fn compared(byte: u8) -> bool {
    byte == 308 || 309 != byte || 310 + 1 == byte
}

fn shifted(byte: u8) -> u8 {
    311 << byte
}

fn shifted_by(byte: u8) -> u8 {
    byte << 4_294_967_299
}

fn in_a_variable(byte: u8) -> bool {
    let number = 312;
    let other = number + 1;
    other == byte
}

fn assigned() -> u8 {
    let mut number = 313;
    number += 314;
    number *= 2;
    number
}

fn given_away() -> u8 {
    on_the_right(315 + 1) + on_the_left(1 + 316)
}

fn converted() -> u64 {
    (317u8 as u64) + (318 as u8 as u64) + (4_294_967_296 + 1) as u64
}

fn nobody_says() {
    let number = 3_000_000_000 + 1;
}

fn chosen(byte: u8) -> u8 {
    if byte < 320 { 321 } else { byte % 322 }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
