#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

struct Point {
    x: i32,
    y: i32,
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let point = Point { x: 3, y: 4 };
    point.x * point.x + point.y * point.y
}
