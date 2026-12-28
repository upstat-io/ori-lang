//! Variables that are read before they have a value.
#![no_std]
#![no_main]
#![allow(unused)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn takes(_: i32) -> bool {
    true
}

fn takes_two(a: i32, b: i32) -> i32 {
    a + b
}

fn never() -> i32 {
    let x: i32;
    x
}

fn never_without_a_type() {
    let x;
    takes(x);
}

fn never_of_each_type() {
    let a: u8;
    takes(a as i32);
    let b: bool;
    takes(b as i32);
    let c: char;
    takes(c as i32);
    let d: i64;
    takes(d as i32);
    let e: usize;
    takes(e as i32);
    let f: ();
    f
}

fn never_compared() -> bool {
    let x: u32;
    x < return true
}

fn too_early_before_a_call() {
    let x: i32;
    let y = x;
    takes(3);
    x = 1;
}

fn without_else(c: bool) -> i32 {
    let x: i32;
    if c {
        x = 1;
    }
    x
}

fn with_else(c: bool) -> i32 {
    let x: i32;
    if c {
        x = 1;
    } else {
        takes(2);
    }
    x
}

fn only_in_else(c: bool) -> i32 {
    let x: i32;
    if c {
        takes(2);
    } else {
        x = 1;
    }
    x
}

fn in_two_of_three(c: i32) -> i32 {
    let x: i32;
    if c == 1 {
        x = 1;
    } else if c == 2 {
        x = 2;
    } else {
        takes(3);
    }
    x
}

fn in_one_of_three(c: i32) -> i32 {
    let x: i32;
    if c == 1 {
    } else if c == 2 {
        x = 2;
    } else {
    }
    x
}

fn as_the_last_thing(c: bool) -> i32 {
    let x: i32;
    if c {
        x = 1
    }
    x
}

fn in_a_block_of_its_own(c: bool) -> i32 {
    let x: i32;
    if c {
        {
            x = 1;
        }
    }
    x
}

fn deeper_inside(c: bool) -> i32 {
    let x: i32;
    if c {
        takes({
            x = 1;
            2
        });
    }
    x
}

fn behind_another(c: bool, d: bool) -> i32 {
    let x: i32;
    if c {
        if d {
            x = 1;
        } else {
            return 2;
        }
    }
    x
}

fn two_choices(c: bool, d: bool) -> i32 {
    let mut x: i32;
    if c {
        x = 1;
    }
    if d {
        x = 2;
    } else {
        takes(3);
    }
    x
}

fn in_the_other_way(c: bool) {
    let x: i32;
    if c {
        x = 1;
    } else {
        takes(x);
    }
}

fn nested(c: bool, d: bool) -> i32 {
    let x: i32;
    if c {
        if d {
            x = 1;
        }
    } else {
        x = 2;
    }
    x
}

fn in_a_while(c: bool) -> i32 {
    let x: i32;
    while c {
        x = 1;
        break;
    }
    x
}

fn before_a_break(c: bool) -> i32 {
    let x: i32;
    loop {
        if c {
            break;
        }
        x = 1;
        break;
    }
    x
}

fn break_instead() -> i32 {
    let x: i32;
    loop {
        x = break;
    }
    x
}

fn continue_instead(mut c: bool) -> i32 {
    let x: i32;
    while c {
        c = false;
        x = continue;
    }
    x
}

fn every_round_anew() {
    loop {
        let x: i32;
        takes(x + 1);
    }
}

fn set_in_the_round_before(mut n: i32) {
    let mut x: i32;
    while n > 0 {
        if n == 5 {
            takes(x);
        }
        x = n;
        n -= 1;
    }
}

fn set_later_in_the_round_before(mut n: i32) {
    let mut x: i32;
    while n > 0 {
        takes(x);
        if n == 5 {
            x = n;
        }
        n -= 1;
    }
}

fn set_in_the_condition(mut n: i32) -> i32 {
    let mut x: i32;
    while {
        n -= 1;
        n > 0
    } {
        x = n;
        while x > 3 {
            x -= 1;
        }
    }
    x
}

fn and(c: bool) -> i32 {
    let x: i32;
    c && {
        x = 1;
        true
    };
    x
}

fn or(c: bool) -> i32 {
    let x: i32;
    if c || {
        x = 1;
        true
    } {
        x
    } else {
        2
    }
}

fn only_when_true(c: bool) -> i32 {
    let x: i32;
    if c && {
        x = 1;
        true
    } {
        x
    } else {
        x
    }
}

fn from_a_block(c: bool) -> i32 {
    let x: i32;
    let y = 'out: {
        if c {
            break 'out 3;
        }
        x = 1;
        4
    };
    x + y
}

fn operators() {
    let a: i32;
    a += 1;
    let b: i32;
    b -= 1;
    let c: i32;
    c *= 1;
    let d: i32;
    d /= 1;
    let e: i32;
    e %= 1;
    let f: i32;
    f ^= 1;
    let g: i32;
    g &= 1;
    let h: i32;
    h |= 1;
    let i: i32;
    i <<= 1;
    let j: i32;
    j >>= 1;
    let mut k: i32;
    k += 1;
}

fn in_expressions() {
    let a: i32;
    let b = -a;
    let c: bool;
    let d = !c;
    let e: i32;
    let f = e < 3;
    let g: i32;
    let h = 3 * g;
    let i: i32;
    let j = i as u8;
    let k: i32;
    let _ = k;
    let l: i32;
    l;
    let m: i32;
    let n = { m };
    let o: i32;
    let p = (o);
}

fn as_a_condition() {
    let a: bool;
    if a {}
    let b: bool;
    while b {}
    let c: i32;
    while c < 3 {}
    let d: bool;
    d && true;
    let e: bool;
    true || e;
}

fn as_an_argument() {
    let y: i32;
    takes_two(
        {
            y = 1;
            2
        },
        y,
    );
}

fn itself() {
    let x: i32;
    x = x + 1;
    let y: i32 = {
        let y: i32;
        y
    };
}

fn read_again(c: bool) -> i32 {
    let x: i32;
    takes(x);
    takes(x);
    if c {
        takes(x);
    }
    x
}

fn returned_early(c: bool) -> i32 {
    let x: i32;
    if c {
        return x;
    }
    x = 1;
    x
}

fn leaves_instead(c: bool, d: bool) -> i32 {
    let x: i32;
    if c {
        x = 1;
    } else if d {
        return 3;
    }
    x
}

fn never_gets_there() -> i32 {
    let x: i32;
    loop {}
    x
}

fn conditions_are_not_understood() -> i32 {
    let x: i32;
    if true {
        x = 1;
    }
    let y: i32;
    while true {
        y = 1;
        break;
    }
    x + y
}

fn shadowed() -> i32 {
    let x = 1;
    {
        let x: i32;
        takes(x);
    }
    x
}

macro_rules! read {
    ($name:ident) => {
        takes($name)
    };
}

macro_rules! whole {
    () => {
        let inner: i32;
        takes(inner);
    };
}

macro_rules! set {
    ($name:ident) => {
        $name = 1;
    };
}

fn in_macros(c: bool) {
    let x: i32;
    read!(x);
    whole!();
    let y: i32;
    if c {
        set!(y);
    }
    takes(y);
}

fn mutable(c: bool) -> i32 {
    let mut x: i32;
    if c {
        x = 1;
        x = 2;
    }
    x
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
