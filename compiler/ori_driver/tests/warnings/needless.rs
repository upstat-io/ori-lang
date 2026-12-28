//! Variables, values and `mut` that a function could do without.
#![no_std]
#![no_main]
#![allow(dead_code, path_statements, unused_must_use, unused_unsafe)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn c(_: i32) -> bool {
    true
}

fn f() -> i32 {
    1
}

/// The first of each kind says which lint it is, so all kinds are here.
fn first_of_each(a: i32) -> i32 {
    let mut b = 1;
    b = 2;
    let mut c = 3;
    b + c
}

fn both_branches(b: bool) -> i32 {
    let mut x = 0;
    if b {
        x = 1;
    } else {
        x = 2;
    }
    x
}

fn loop_or_behind(b: bool) -> i32 {
    let mut x = 0;
    while c(1) {
        x = 1;
        c(x);
    }
    x = 2;
    x
}

fn loop_left(b: bool) -> i32 {
    let mut x = 0;
    loop {
        if b {
            x = 1;
            break;
        }
        x = 2;
        c(x);
    }
    x
}

fn else_leaves(b: bool) -> i32 {
    let mut x = 0;
    if b {
    } else {
        x = 1;
        return x;
    }
    x = 2;
    x
}

fn values_of_a_let(b: bool) -> i32 {
    let mut x = if b { 1 } else { 2 };
    x = 3;
    x
}

fn values_of_a_let_in_a_loop(b: bool) {
    while c(1) {
        let mut x = if b { 1 } else { 2 };
        x = 3;
        c(x);
    }
}

fn values_in_blocks(b: i32) -> i32 {
    let mut x = {
        c(1);
        if b == 1 {
            { 1 }
        } else if b == 2 {
            2
        } else {
            return 3;
        }
    };
    x = 4;
    x
}

fn lazy_let(a: bool, b: bool) -> bool {
    let mut x = a && b;
    x = true;
    let mut y = a || b && !a;
    y = x;
    y
}

fn call_in_a_loop() {
    loop {
        let mut x = f();
        c(x);
        x = 5;
    }
}

fn number_in_a_loop() {
    loop {
        let mut x = 1;
        c(x);
        x = 5;
    }
}

fn call_in_a_branch_in_a_loop(b: bool) {
    loop {
        let mut x = if b { f() } else { 1 };
        c(x);
        x = 5;
    }
}

fn converted_call_in_a_loop() {
    loop {
        let mut x = f() as i64;
        c(x as i32);
        x = 5;
    }
}

fn needlessly_converted(b: bool) {
    let mut x = 1 as i32;
    x = f() as i32;
    loop {
        let mut y = f() as i32;
        c(y);
        y = 2;
        let mut z = (if b { f() } else { 3 }) as i32;
        c(z);
        z = 4;
    }
}

fn other_branch_in_a_loop(b: bool) {
    while c(1) {
        let mut x = 1;
        c(x);
        if b {
            x = 2;
        } else {
            x = 3;
            c(x);
        }
    }
}

fn other_branch_and_out(b: bool) {
    while c(1) {
        let mut x = 1;
        c(x);
        if b {
            x = 2;
            break;
        } else {
            x = 3;
            c(x);
        }
    }
}

fn round_after_round(n: i32) -> i32 {
    let mut x = 0;
    let mut last = 0;
    while x < n {
        last = x;
        x += 1;
    }
    x
}

fn only_for_the_next_round(n: i32) -> i32 {
    let mut x = 0;
    let mut before = 0;
    loop {
        if x > n {
            return before;
        }
        before = x;
        x += 1;
        if x == 7 {
            before = 8;
            break;
        }
    }
    x
}

fn never_read(mut a: i32) {
    let mut x = 1;
    x = 2;
    x += 3;
    a = 4;
}

fn never_read_in_a_branch(b: bool) {
    let x;
    if b {
        x = 1;
    } else {
        x = 2;
    }
}

fn passed(mut a: i32) -> i32 {
    a = 5;
    a
}

fn passed_and_read_sometimes(mut a: i32, b: bool) -> i32 {
    if b {
        c(a);
    }
    a = 5;
    a
}

fn passed_and_changed(mut a: i32) {
    a += 5;
}

fn changed_at_the_end(b: i32) {
    let mut x = b;
    c(x);
    x += 1;
}

fn changed_only() {
    let mut x = 0;
    x += 1;
}

fn changed_by_itself() {
    let mut x = 0;
    x = x + 1;
    let mut y = 0;
    y += y;
}

fn changed_before(b: i32) -> i32 {
    let mut x = b;
    x += 1;
    x = 2;
    x
}

fn mentioned() {
    let x = 5;
    let _ = x;
    let y = 6;
    y;
    let mut z = 7;
    z = 8;
    let _ = z;
}

fn no_value() {
    let x: i32;
    let y = return;
    let z = 5;
}

fn no_value_but_used() {
    let y: i32 = return;
    c(y);
}

fn a_value_on_one_way(b: bool) {
    let y: i32 = if b { 1 } else { return };
}

fn used_where_nobody_comes(b: bool) -> i32 {
    let x = 1;
    let y: i32;
    return 2;
    x + y
}

fn needless_mut(mut a: i32, mut b: i32) -> i32 {
    let mut x = a;
    let mut y;
    y = b;
    let mut z;
    loop {
        z = 1;
        break;
    }
    let mut _w = 5;
    x + y + z
}

fn needless_mut_and_unused(mut a: i32) {
    let mut x = 5;
    let mut y: i32;
}

fn needed_mut(b: bool) -> i32 {
    let mut x;
    if b {
        x = 1;
        c(x);
    }
    x = 2;
    let mut y;
    if b {
        y = 3;
    } else {
        y = 4;
    }
    x + y
}

fn needed_mut_in_a_loop(b: bool) {
    let mut outside: i32;
    loop {
        let mut inside: i32;
        outside = 1;
        inside = 2;
        c(outside + inside);
    }
}

macro_rules! declares {
    ($name:ident) => {
        let $name = 1;
    };
}

macro_rules! declares_its_own {
    () => {
        let mut inner = 1;
        inner = 2;
    };
}

macro_rules! declares_mut {
    ($name:ident) => {
        let mut $name = 1;
    };
}

macro_rules! assigns {
    ($name:ident) => {
        $name = 7;
    };
}

macro_rules! declares_and_assigns {
    ($name:ident, $change:expr) => {
        let mut $name = 1;
        $change;
    };
}

macro_rules! declares_what_it_gets {
    ($name:pat, $value:expr) => {
        let $name = $value;
    };
}

fn macros() -> i32 {
    declares!(outer);
    declares_its_own!();
    let mut x = 1;
    c(x);
    assigns!(x);
    assigns!(x);
    declares_mut!(unchanged);
    declares_and_assigns!(together, together = 2);
    declares_what_it_gets!(mut given, 1);
    given = 2;
    c(unchanged);
    x
}

fn blocks() {
    let mut x = {
        f();
        5
    };
    x = 'a: {
        if c(1) {
            break 'a 6;
        }
        7
    };
    let mut y = loop {
        if c(2) {
            break 8;
        }
        break 9;
    };
    y = unsafe { 10 };
    let mut z = return;
}

fn without_a_number(b: bool) {
    let mut x = if b {};
    x = ();
    let mut y = {
        c(1);
    };
    y = loop {
        break;
    };
    let mut z = 'a: {
        if b {
            break 'a;
        }
    };
    z = x;
    z
}

fn numbers_of_each_kind(a: u8, b: i64) {
    let mut x = 1 + 2;
    x = -3;
    let mut y = a as i32;
    y = !y;
    let mut z = b * 2;
    z >>= 2;
    let mut w = a > 3;
    w ^= true;
    let mut v = 'x';
    v = 'y';
}

#[allow(unused_assignments)]
fn allowed() -> i32 {
    let mut x = 1;
    x = 2;
    x
}

fn allowed_inside(#[allow(unused_variables)] a: i32, #[allow(unused_mut)] mut b: i32) -> i32 {
    #[allow(unused_variables)]
    let y = 1;
    let mut x = 1;
    #[allow(unused_assignments)]
    {
        x = 2;
    }
    x = 3;
    x + b
}

#[expect(unused_variables, unused_assignments, unused_mut)]
fn expected(a: i32) {
    let mut x = 1;
    x = 2;
    let mut y = 3;
}

#[expect(unused_variables)]
fn expected_for_nothing(a: i32) -> i32 {
    a
}

struct Type;

impl Type {
    fn new(a: i32, _b: i32) -> i32 {
        let _c = 1;
        2
    }
}

trait Trait {
    fn required(a: i32);
}

impl Trait for Type {
    fn required(a: i32) {}
}

const fn constant(a: i32) -> i32 {
    let mut b = 1;
    2
}

fn inside(a: i32) {
    fn another(b: i32) {}
}

#[unsafe(no_mangle)]
extern "C" fn main(count: i32) -> i32 {
    0
}
