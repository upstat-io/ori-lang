//! What the programs have in common: how they end when something goes wrong, how they print, and sums that many of them
//! need. No program uses all of it.
#![allow(dead_code, unused_imports, unused_macros)]

pub mod numbers;

#[link(name = "c")]
unsafe extern "C" {
    safe fn putchar(byte: i32) -> i32;
    safe fn abort() -> !;
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    abort()
}

/// The precompiled `core` that rustc links names this function, although nothing unwinds here.
#[unsafe(no_mangle)]
extern "C" fn rust_eh_personality() {}

pub fn put(byte: u8) {
    putchar(byte as i32);
}

pub fn space() {
    put(b' ');
}

pub fn line() {
    put(b'\n');
}

/// Writes text, given as single characters because strings are more than these programs may use.
macro_rules! say {
    ($($character:literal)+) => {
        $($crate::shared::put($character as u8);)+
    };
}
pub(crate) use say;

pub fn number(value: u64) {
    in_base(value, 10);
}

pub fn signed(value: i64) {
    if value < 0 {
        put(b'-');
        // Turning the bits around and adding one also works for the smallest number, which has no positive twin.
        number(!(value as u64) + 1);
    } else {
        number(value as u64);
    }
}

/// Writes a number with letters for the digits from ten on.
pub fn in_base(value: u64, base: u64) {
    if value >= base {
        in_base(value / base, base);
    }
    let digit = (value % base) as u8;
    put(if digit < 10 { b'0' + digit } else { b'a' + digit - 10 });
}

/// Writes a number with spaces before it, so that its last digit ends in this column.
pub fn right(value: u64, width: u64) {
    let mut used = numbers::digits(value, 10);
    while used < width {
        space();
        used += 1;
    }
    number(value);
}
