#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

enum Shape {
    Square(i32),
    Rect(i32, i32),
}

fn area(shape: Shape) -> i32 {
    match shape {
        Shape::Square(a) => a * a,
        Shape::Rect(a, b) => a * b,
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let square = area(Shape::Square(3));
    let rect = area(Shape::Rect(4, 5));
    square + rect
}
