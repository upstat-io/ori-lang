//! Macros that turn into nothing where a value is due, or into more than a value.
#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

macro_rules! nothing {
    () => {};
}

macro_rules! statement {
    ($value:expr) => {
        $value;
    };
}

macro_rules! two {
    () => {
        1;
        2
    };
}

macro_rules! ends_in_nothing {
    () => {{
        let _one = 1;
        nothing!()
    }};
}

fn as_a_statement() {
    nothing!();
    nothing! {}
    nothing![];
}

fn at_the_end() {
    nothing!()
}

fn instead_of_a_number() -> i32 {
    nothing!()
}

fn in_a_branch(first: bool) {
    if first { nothing!() } else { nothing!() }
}

fn in_a_block() {
    let _none = { nothing!() };
    { nothing!() };
}

fn in_front_of_a_call() -> i32 {
    nothing!().min(1)
}

fn inside_of_another() {
    ends_in_nothing!()
}

fn with_a_semicolon() -> i32 {
    statement!(1)
}

fn two_statements() -> i32 {
    two!()
}

fn after_an_attribute() {
    #[allow(unused)]
    nothing!()
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    as_a_statement();
    at_the_end();
    in_a_branch(true);
    in_a_block();
    inside_of_another();
    after_an_attribute();
    instead_of_a_number() + in_front_of_a_call() + with_a_semicolon() + two_statements()
}
