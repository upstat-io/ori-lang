//! Functions that nobody can ever call, since nothing is what they ask for.
#![no_std]
#![no_main]
#![feature(trivial_bounds)]
#![allow(trivial_bounds, unused)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

trait Named {
    type Name;

    fn name(self) -> i32;

    fn own(self) -> Self::Name;
}

fn takes(_: <u8 as Named>::Name) //~ functions with bounds that can never hold
where
    u8: Named,
{
}

fn gives() -> <&'static u8 as Named>::Name //~ functions with bounds that can never hold
where
    &'static u8: Named,
{
    loop {}
}

fn calls() -> i32 //~ functions with bounds that can never hold
where
    u8: Named,
{
    1u8.name()
}

impl Named for u16 {
    type Name = u8;

    fn name(self) -> i32 {
        self as i32
    }

    fn own(self) -> u8 {
        self as u8
    }
}

/// The type checker believes the bound, and the implementation says something else.
fn contradicts(of: u16) -> i64 //~ functions with bounds that can never hold
where
    u16: Named<Name = i64>,
{
    of.own()
}

fn holds(of: u16) -> u8
where
    u16: Named<Name = u8>,
{
    of.own()
}

/// What a function asks about lifetimes only shows where somebody calls it.
fn longer_than_any() //~ functions with bounds that can never hold
where
    for<'a> &'a u8: 'static,
{
}

fn longer_than_one<'b>(_: usize) //~ functions with bounds that can never hold
where
    for<'a> &'a u8: 'b,
{
}

struct Names;

impl Names
where
    for<'a> &'a u8: 'static,
{
    fn own() {} //~ functions with bounds that can never hold
}

trait Says {
    fn says(self)
    where
        for<'a> &'a u8: 'static;
}

impl Says for u8 {
    fn says(self) {} //~ functions with bounds that can never hold
}
