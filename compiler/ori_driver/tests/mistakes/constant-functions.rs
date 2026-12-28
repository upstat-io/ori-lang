//! Constant functions that call functions which are not constant.
#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {
    safe fn abs(of: i32) -> i32;
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn plain(of: i32) -> i32 {
    of
}

const fn constant(of: i32) -> i32 {
    of + 1
}

trait Turned {
    fn turned(self) -> Self;
    fn zero() -> Self;
}

pub(crate) trait Shown {
    fn shown(self);
}

impl Turned for i32 {
    fn turned(self) -> i32 {
        -self
    }

    fn zero() -> i32 {
        0
    }
}

impl Shown for i32 {
    fn shown(self) {
        abs(self);
    }
}

struct Names;

impl Names {
    fn plain(of: i32) -> i32 {
        of
    }

    const fn constant(of: i32) -> i32 {
        of
    }
}

const fn functions(of: i32) -> i32 {
    constant(plain(of)) + abs(of)
}

const fn methods(of: i32) -> i32 {
    of.shown();
    Names::plain(of.turned()) + <i32 as Turned>::zero() + Names::constant(of)
}

const fn through_a_variable(of: i32) -> i32 {
    let called = plain;
    called(of)
}

const fn in_a_branch(of: i32) -> i32 {
    if of > 1 { plain(1) } else { 0 }
}

/// What the function cannot get to does not count.
#[allow(unreachable_code)]
const fn behind_the_end(of: i32) -> i32 {
    return of;
    plain(of)
}

/// The variable without a value is the second thing to mend.
const fn with_another_mistake() -> i32 {
    let unset: i32;
    plain(unset)
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    functions(1)
        + methods(2)
        + through_a_variable(3)
        + in_a_branch(4)
        + behind_the_end(5)
        + with_another_mistake()
}
