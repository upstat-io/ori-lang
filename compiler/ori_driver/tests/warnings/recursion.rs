//! Functions that cannot end without a call of themselves that ends first, and some that can.
#![no_std]
#![no_main]
#![allow(dead_code)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[link(name = "c")]
unsafe extern "C" {
    fn abort() -> !;
}

fn c(_: i32) -> bool {
    true
}

fn at_once() {
    at_once()
}

fn as_an_argument(n: i32) -> i32 {
    as_an_argument(as_an_argument(n) + 1)
}

fn on_both_ways(n: i32) -> i32 {
    if n > 0 { on_both_ways(n - 1) } else { on_both_ways(n + 1) }
}

fn behind_a_choice(n: i32) -> i32 {
    let mut m = n;
    if n > 0 {
        m += 1;
    }
    behind_a_choice(m)
}

fn on_one_way(n: i32) -> i32 {
    if n > 0 { on_one_way(n - 1) } else { 0 }
}

fn behind_a_return(n: i32) -> i32 {
    if n == 0 {
        return 1;
    }
    behind_a_return(n - 1)
}

fn in_a_condition(n: i32) -> bool {
    in_a_condition(n) && c(n)
}

fn perhaps_in_a_condition(n: i32) -> bool {
    c(n) && perhaps_in_a_condition(n)
}

fn both_in_a_condition(n: i32) -> bool {
    (c(n) || both_in_a_condition(n - 1)) && both_in_a_condition(n + 1)
}

fn in_a_loop(n: i32) {
    loop {
        in_a_loop(n);
    }
}

fn behind_a_loop(mut n: i32) {
    while n > 0 {
        n -= 1;
    }
    behind_a_loop(n)
}

fn perhaps_in_a_loop(n: i32) {
    while n > 0 {
        perhaps_in_a_loop(n);
    }
}

fn behind_an_endless_loop(n: i32) {
    loop {}
    #[allow(unreachable_code)]
    behind_an_endless_loop(n)
}

fn or_an_endless_loop(n: i32) {
    if n > 0 {
        loop {}
    }
    or_an_endless_loop(n)
}

fn or_a_loop_left(n: i32) -> i32 {
    let m = loop {
        if n > 0 {
            break 1;
        }
        if n < 0 {
            continue;
        }
        break or_a_loop_left(n);
    };
    or_a_loop_left(m)
}

fn or_the_end_of_the_program(n: i32) {
    if n > 0 {
        unsafe { abort() }
    }
    or_the_end_of_the_program(n)
}

fn behind_something_that_can_fail(n: i32) -> i32 {
    let m = 100 / n;
    behind_something_that_can_fail(m + 1)
}

fn over_another(n: i32) {
    the_other(n)
}

fn the_other(n: i32) {
    over_another(n)
}

fn never_ends() -> ! {
    never_ends()
}

#[allow(unconditional_recursion)]
fn allowed() {
    allowed()
}

#[expect(unconditional_recursion)]
fn expected() {
    expected()
}

const fn constant(n: i32) -> i32 {
    constant(n)
}

#[unsafe(no_mangle)]
extern "C" fn exported(n: i32) -> i32 {
    exported(n)
}

struct One;
struct Other;

impl One {
    fn associated(n: i32) -> i32 {
        One::associated(n)
    }

    fn by_its_type(n: i32) -> i32 {
        Self::by_its_type(n)
    }
}

trait Named {
    fn name(n: i32) -> i32;
    fn length(n: i32) -> i32;
}

impl Named for One {
    fn name(n: i32) -> i32 {
        <One as Named>::name(n)
    }

    fn length(n: i32) -> i32 {
        Self::name(n)
    }
}

impl Named for Other {
    fn name(n: i32) -> i32 {
        <One as Named>::name(n)
    }

    fn length(n: i32) -> i32 {
        if n > 0 { Other::length(n) } else { <Self as Named>::length(n) }
    }
}

trait Counted {
    fn count(self) -> Self;
}

impl Counted for i32 {
    fn count(self) -> i32 {
        self.count()
    }
}

impl Counted for u8 {
    fn count(self) -> u8 {
        (self as i32).count() as u8
    }
}

fn same_name(n: i32) {
    fn same_name(n: i32) {
        c(n);
    }
    same_name(n)
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
