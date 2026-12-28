//! What the test programs have in common.
#![allow(dead_code)]

#[link(name = "c")]
unsafe extern "C" {
    safe fn putchar(byte: i32) -> i32;
    safe fn abort() -> !;
    safe fn exit(status: i32) -> !;
    safe fn fork() -> i32;
    // Both take a pointer, which may be null. Zero is handed over in the same way.
    safe fn wait(status: usize) -> i32;
    safe fn fflush(stream: usize) -> i32;
    safe fn prctl(option: i32, value: u64) -> i32;
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    abort()
}

#[unsafe(no_mangle)]
extern "C" fn rust_eh_personality() {}

pub fn put(byte: u8) {
    putchar(byte as i32);
}

pub fn line() {
    put(b'\n');
}

pub fn number(value: i64) {
    if value < 0 {
        put(b'-');
    }
    digits(if value < 0 { !(value as u64) + 1 } else { value as u64 });
}

pub fn digits(value: u64) {
    if value >= 10 {
        digits(value / 10);
    }
    put(b'0' + (value % 10) as u8);
}

/// Writes a number and a space.
pub fn show(value: i64) {
    number(value);
    put(b' ');
}

/// Whether this is the one of two processes that is to try something. The other one waits until that has ended.
pub fn may_fail() -> bool {
    fflush(0);
    if fork() == 0 {
        // If this process crashes, as it may well do, the system writes no dump of it.
        prctl(4, 0);
        return true;
    }
    wait(0);
    false
}

/// Ends the process that has tried something, so that what it has written is seen.
pub fn survived() -> ! {
    line();
    exit(0)
}
