//! Functions that ask something about lifetimes, and are called where it holds.
#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[link(name = "c")]
unsafe extern "C" {
    safe fn putchar(character: i32) -> i32;
    safe fn abs(of: i32) -> i32
    where
        u8: 'static;
}

fn one_outlives_the_other<'a, 'b>(of: i32) -> i32
where
    'a: 'b,
{
    of + 1
}

fn outlives_all<'a>(of: i32) -> i32
where
    'a: 'static,
{
    of + 2
}

fn of_a_number(of: i32) -> i32
where
    u8: 'static + Copy,
    for<'a> &'a u8: Copy,
    for<'a> fn(&'a u8): 'a,
{
    of + 3
}

struct Of<'a>(#[allow(dead_code)] &'a u8);

impl<'a> Of<'a>
where
    'a: 'static,
{
    fn own(of: i32) -> i32 {
        of + 4
    }
}

trait Says {
    fn says<'a, 'b>(self) -> i32
    where
        'a: 'b,
        Self: 'a;
}

impl Says for i32
where
    u16: Copy,
{
    fn says<'a, 'b>(self) -> i32
    where
        'a: 'b,
        Self: 'a,
    {
        self + 5
    }
}

fn show(of: i32) {
    putchar(97 + of % 26);
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(one_outlives_the_other(1));
    show(outlives_all(2));
    show(of_a_number(4));
    show(Of::own(5));
    show(6.says());
    show(<i32 as Says>::says(7));
    show(abs(-8));
    putchar(10);
    0
}
