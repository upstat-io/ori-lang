#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

unsafe extern "C" {
    safe fn putchar(character: i32) -> i32;
}

fn larger(a: i32, b: i32) -> i32 {
    if a > b { a } else { b }
}

fn combine(a: i32, b: i32, c: i32, d: i32) -> i32 {
    a * b + c * d
}

fn greet() {
    putchar('h' as i32);
    putchar('i' as i32);
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    greet();
    larger(3, combine(1, 2, 3, 4))
}
