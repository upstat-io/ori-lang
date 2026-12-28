//! Uses of what asks for something about lifetimes that does not hold.
#![no_std]
#![no_main]
#![allow(unused)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn longer_than_any() //~ functions with bounds that can never hold
where
    for<'a> &'a u8: 'static,
{
}

fn calls() {
    longer_than_any();
}

/// It believes the same as what it calls.
fn calls_and_believes() //~ functions with bounds that can never hold
where
    for<'a> &'a u8: 'static,
{
    longer_than_any();
}

#[link(name = "c")]
unsafe extern "C" {
    safe fn abs(of: i32) -> i32
    where
        for<'a> &'a u8: 'static;
}

fn calls_from_elsewhere() -> i32 {
    abs(1) //~ functions with bounds that can never hold
}

struct Bound
where
    for<'a> &'a u8: 'static;

struct Free;

fn declares() {
    let nowhere: *const Bound; //~ types with bounds that can never hold
    let fine: *const Free;
}

trait Named<'a> {
    fn name(self) -> i32;

    fn length() -> i32
    where
        'a: 'static;
}

impl<'a> Named<'a> for u8 {
    fn name(self) -> i32 {
        1
    }

    fn length() -> i32 {
        2
    }
}

/// The bound decides for which lifetime the function is called, and that one is not long enough.
fn promised<'a>(of: u8) -> i32
where
    u8: Named<'a>,
{
    <u8 as Named>::length() //~ lifetimes
}
