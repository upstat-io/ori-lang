//! What is missing is said once, where it comes from. Whatever it is handed on to says nothing new.
#![no_std]
#![no_main]
#![allow(unused, unreachable_code)]

#[link(name = "c")]
unsafe extern "C" {
    safe fn putchar(of: i32) -> i32;
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[derive(Clone, Copy)] //~ `#[derive(Clone)]`
struct Point {
    x: i32,
    half: f64,
}

impl Point {
    fn sum(self) -> i32 { //~ values of type `Point`
        self.x
    }

    fn first(&self) -> i32 {
        self.x //~ references
    }

    fn twice(&mut self) -> i32 {
        self.x += self.x; //~ references
        self.x
    }
}

enum Choice {
    One,
    Two(i32),
}

fn sum(of: (i32, i32)) -> i32 { //~ values of type `(i32, i32)`
    of.0 + of.1
}

fn pair() -> (i32, i32) { //~ values of type `(i32, i32)`
    (1, 2)
}

fn apply(of: fn(i32) -> i32) -> i32 { //~ values of type `fn(i32) -> i32`
    of(1)
}

fn named(of: i32) -> i32 {
    of
}

fn arrays() -> i32 {
    let mut all = [1, 2, 3]; //~ arrays
    let copied: [i32; 3] = all;
    all[0] = copied[1] * 2;
    copied[0] + all[1]
}

fn fractions(of: i32, is_small: bool) -> bool {
    let half = 0.5; //~ floating-point numbers
    let mut sum = half + half * half;
    sum += half;
    let turned = -sum;
    let given = of as f32; //~ values of type `f32`
    let largest = if turned > sum { turned } else { sum };
    let whole: f64 = { largest };
    let number = whole as i32;
    let either = if is_small {
        1.5 //~ floating-point numbers
    } else {
        whole
    };
    let inside = {
        let inner = 2.5; //~ floating-point numbers
        inner * 3.5 //~ floating-point numbers
    };
    inside < sum
}

fn closures() {
    let twice = |of: i32| of * 2; //~ closures
    let fraction = || 0.5; //~ closures
    let made = fraction();
    putchar(twice(33));
}

fn tuples() -> i32 {
    let pair_of_two = (3, 4); //~ tuples
    let (first, second) = pair_of_two;
    sum((1, 2)); //~ tuples
    sum(pair_of_two);
    first + pair_of_two.1
}

fn from_calls() -> i32 {
    let made = pair(); //~ values of type `(i32, i32)`
    sum(pair()); //~ values of type `(i32, i32)`
    sum(made) + made.0
}

fn pointers_to_functions() {
    let pointer: fn(i32) -> i32 = named; //~ function pointers
    apply(named); //~ function pointers
    apply(pointer);
    pointer(3);
}

fn structs() -> i32 {
    let point = Point { x: 1, half: 0.5 }; //~ structs
    let other = point;
    let half = other.half;
    Point::sum(point) + point.sum() + point.first() + point.x
}

fn enums() {
    let one = Choice::One; //~ values of type `Choice`
    let two = Choice::Two(2); //~ values of type `Choice`
    let same = two;
}

fn references(of: i32) -> i32 {
    let to = &of; //~ references
    let same: &i32 = to;
    let ref named = of; //~ references
    *to + *same + *named
}

/// Nothing is wrong with a parameter that nobody uses, so it is named where it is first used.
fn parameters(one: &i32, other: &i32, unused: &i32, mut last: *const &i32) -> i32 {
    let later = || *other; //~ closures
    let larger = if *one > 1 { //~ references
        *one
    } else {
        *other //~ references
    };
    let same = other;
    last = last; //~ references
    larger + *other + *one + *same
}

fn wide_numbers(of: i32) -> bool {
    let wide = of as u128; //~ values of type `u128`
    let more = wide * wide << 3;
    more > 5 //~ values of type `u128`
}

fn texts() -> usize {
    let text: &'static str = "text"; //~ strings
    let same = text;
    same.len() //~ functions of other crates, such as `core::str::<impl str>::len`
}

/// Where no value says anything about its type, the variable does.
fn without_a_value() {
    let later: f64; //~ values of type `f64`
    later = 1.5; //~ floating-point numbers
    let same = later;
    let never: &'static str = loop {}; //~ values of type `&str`
    let other = never;
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
