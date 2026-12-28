//! What the lints on the syntax tree speak about, each of it alone in the body of a function.
#![no_std]
#![no_main]
#![allow(dead_code, unused_variables, unused_assignments, unused_must_use, unreachable_code)]
#![warn(unsafe_code, ambiguous_negative_literals)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

trait Shape {}

trait Added {
    fn plus(self, other: i32) -> i32;
}

impl Added for i32 {
    fn plus(self, other: i32) -> i32 {
        other
    }
}

fn same(number: i32) -> i32 {
    number
}

unsafe fn unsafe_same(number: i32) -> i32 {
    number
}

fn a_condition(yes: bool) {
    if (yes) {}
}

fn a_condition_of_a_loop(yes: bool) {
    while (yes) {}
}

fn a_choice(number: i32) -> u8 {
    match (number) {
        _ => number,
    }
}

fn an_arm(number: i32) -> u8 {
    match number {
        _ => (number),
    }
}

fn what_is_gone_through(number: i32) -> u8 {
    for one in (0..number) {}
    number
}

fn what_is_taken_apart(number: i32) -> u8 {
    if let 1 = (number) {}
    number
}

fn a_result(number: i32) -> i32 {
    return (number);
}

fn a_last_expression(number: i32) -> i32 {
    (number)
}

fn a_result_of_a_loop(number: i32) -> i32 {
    loop {
        break (number);
    }
}

fn an_index(numbers: [i32; 3]) -> u8 {
    numbers[(1)]
}

fn an_assignment(number: i32) {
    let mut other = 1;
    other = (number);
}

fn an_addition(number: i32) {
    let mut other = 1;
    other += (number);
}

fn an_argument(number: i32) -> i32 {
    same((number))
}

fn an_argument_of_a_method(number: i32) -> i32 {
    number.plus((1))
}

fn a_first_value(number: i32) {
    let other = (number);
}

fn a_pattern(number: i32) {
    let (other) = number;
}

fn a_pattern_within_another(numbers: (i32, i32)) -> u8 {
    let ((one), other) = numbers;
    one
}

fn a_type(number: i32) {
    let other: (i32) = number;
}

fn a_type_within_another(shape: &i32) -> u8 {
    let other: &(dyn Shape) = shape;
    1
}

fn a_bound(shape: &i32) -> u8 {
    let other: &dyn (Shape) = shape;
    1
}

fn a_result_of_a_closure(number: i32) -> u8 {
    let closure = || (number);
    closure()
}

fn a_condition_in_braces(yes: bool) {
    if { yes } {}
}

fn an_argument_in_braces(number: i32) -> i32 {
    same({ number })
}

fn an_argument_of_a_method_in_braces(number: i32) -> i32 {
    number.plus({ 1 })
}

fn a_result_in_braces(number: i32) -> i32 {
    return { number };
}

fn an_assignment_in_braces(number: i32) {
    let mut other = 1;
    other = { number };
}

fn a_length_in_braces() -> u8 {
    let numbers: [i32; { 3 }] = [1; 3];
    numbers[0]
}

fn a_number_of_times_in_braces() -> u8 {
    let numbers = [1i32; { 3 }];
    numbers[0]
}

fn an_empty_statement(number: i32) -> i32 {
    let other = number;;
    other
}

fn a_loop_without_end() {
    while true {}
}

fn a_loop_without_end_in_parentheses() {
    while (true) {}
}

fn two_negations(number: i32) -> i32 {
    --number
}

fn a_negation_after_a_call() -> u8 {
    -1i32.abs()
}

fn an_unsafe_block(number: i32) -> i32 {
    unsafe { unsafe_same(number) }
}

fn a_description_of_a_statement(number: i32) {
    /// This is about nothing.
    let other = number;
}

fn deep_inside(yes: bool, number: i32) -> i32 {
    if yes {
        loop {
            if yes {
                return same((number));
            }
        }
    }
    number
}

fn written_by_a_macro(yes: bool, number: i32) -> i32 {
    macro_rules! same {
        ($number:expr) => {
            $number
        };
    }
    if (yes) {
        return same!((number));
    }
    same(same!(number))
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
