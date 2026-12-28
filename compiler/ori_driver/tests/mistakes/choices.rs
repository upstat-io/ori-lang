//! Choices within choices, all of which declare the same variables.
#![no_std]
#![no_main]
#![allow(unused)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

enum Shape {
    Dot(u8),
    Line(u8),
    Square(u8),
    Box(u8, u8),
}

fn width(of: Shape) -> u16 {
    match of {
        Shape::Dot(wide) | (Shape::Line(wide) | (Shape::Square(wide) | Shape::Box(wide, _))) => wide,
    }
}

fn first_inside(of: Shape) -> u16 {
    match of {
        ((Shape::Dot(wide) | Shape::Line(wide)) | Shape::Square(wide)) | Shape::Box(wide, _) => wide,
    }
}

fn two_at_once(of: (Shape, Shape)) -> u16 {
    if let (Shape::Dot(one) | Shape::Line(one), other @ (Shape::Dot(two) | (Shape::Line(two) | Shape::Square(two)))) = of
    {
        return one + two;
    }
    0
}

fn not_in_all(of: Shape) -> u16 {
    match of {
        Shape::Dot(wide) | (Shape::Line(wide) | Shape::Square(_)) | Shape::Box(wide, _) => wide,
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
