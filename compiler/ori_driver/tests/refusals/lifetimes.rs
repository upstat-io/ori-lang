//! What is only good for some time. Nobody checks yet for how long that is, nor whether it has been moved away.
#![no_std]
#![no_main]
#![allow(unused)]

#[link(name = "c")]
unsafe extern "C" {
    fn strlen(text: *const u8) -> usize;
    safe fn length(text: &u8) -> usize;
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

struct Holds<'a>(&'a u8);

trait Named<'a> {
    type Number;

    fn length() -> i32;

    fn name(self) -> i32;
}

impl<'a> Named<'a> for u8 {
    type Number = i32;

    fn length() -> i32 {
        1
    }

    fn name(self) -> i32 {
        2
    }
}

impl<'a> Named<'a> for Holds<'a> {
    type Number = i32;

    fn length() -> i32 {
        let of_all: <Self as Named<'a>>::Number = 3; //~ lifetimes
        Self::length() //~ lifetimes
    }

    fn name(self) -> i32 { //~ values of type `Holds<'_>`
        4
    }
}

fn nobody_looks_at_them(_: &u8, _: &mut u8, unused: *const &u8, _: *const Holds) -> i32 {
    5
}

fn copied(of: &u8, another: &u8) {
    let other = of; //~ references
    let written: &u8 =
        another; //~ references
}

fn moved(from: &mut u8) {
    let first = from; //~ references
    let second = 2;
}

fn given_back(of: &'static u8) -> &'static u8 {
    return of; //~ references
}

fn handed_on(of: &u8) -> usize {
    length(of) //~ references
}

fn behind_a_pointer<'a>(of: *const &'a u8, other: *const Holds<'a>) {
    of; //~ references
    other; //~ lifetimes
}

fn written<'a>() -> i32 {
    let number: <u8 as Named<'a>>::Number = 6; //~ lifetimes
    let function: <u8 as Named<'static>>::Number = 7; //~ lifetimes
    <u8 as Named<'a>>::length() //~ lifetimes
}

fn cast(of: *const u8) {
    of as *const &'static u8; //~ references
}

fn promised<'a>(of: u8) -> i32
where
    u8: Named<'a>,
{
    <u8 as Named>::length(); //~ lifetimes
    of.name() //~ lifetimes
}

fn left_to_the_front_end(of: *const u8) -> i32 {
    unsafe { strlen(of) };
    <u8 as Named>::length() + 8u8.name()
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
