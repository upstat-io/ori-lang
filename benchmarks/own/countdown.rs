//! Reaches a number with six others and the four basic operations, where each number is used at most once and every
//! result is a whole number above zero. The numbers that are left are passed on from step to step.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, say};

/// What one operation gives, or zero if it is not allowed or of no use.
fn result(operation: u32, a: u32, b: u32) -> u32 {
    let large = if a > b { a } else { b };
    let small = if a > b { b } else { a };
    if operation == 0 {
        large + small
    } else if operation == 1 {
        large - small
    } else if operation == 2 {
        if small > 1 { large * small } else { 0 }
    } else if small > 1 && large % small == 0 {
        large / small
    } else {
        0
    }
}

fn pick(index: u32, a: u32, b: u32, c: u32, d: u32, e: u32, f: u32) -> u32 {
    if index == 0 {
        a
    } else if index == 1 {
        b
    } else if index == 2 {
        c
    } else if index == 3 {
        d
    } else if index == 4 {
        e
    } else {
        f
    }
}

/// Goes through all steps that can be taken with the first `count` numbers. After each of them the result stands in
/// place of the first number it was made from, and the last number in place of the second.
macro_rules! for_steps {
    ($count:ident, $a:ident $b:ident $c:ident $d:ident $e:ident $f:ident,
     $x:ident $y:ident $operation:ident $made:ident $($next:ident)+ => $do:block) => {
        let mut i = 0;
        while i < $count {
            let $x = pick(i, $a, $b, $c, $d, $e, $f);
            let mut j = i + 1;
            while j < $count {
                let $y = pick(j, $a, $b, $c, $d, $e, $f);
                let last = pick($count - 1, $a, $b, $c, $d, $e, $f);
                let mut $operation = 0;
                while $operation < 4 {
                    let $made = result($operation, $x, $y);
                    if $made > 0 {
                        let mut index = 0;
                        $(
                            let $next = if index == i {
                                $made
                            } else if index == j {
                                last
                            } else {
                                pick(index, $a, $b, $c, $d, $e, $f)
                            };
                            index += 1;
                        )+
                        let _ = index;
                        $do
                    }
                    $operation += 1;
                }
                j += 1;
            }
            i += 1;
        }
    };
}

fn is_reachable(target: u32, count: u32, a: u32, b: u32, c: u32, d: u32, e: u32, f: u32) -> bool {
    for_steps!(count, a b c d e f, x y operation made na nb nc nd ne nf => {
        if made == target || count > 2 && is_reachable(target, count - 1, na, nb, nc, nd, ne, nf) {
            return true;
        }
    });
    false
}

/// Takes the first step after which the target can still be reached, shows it, and goes on from there.
fn show_steps(target: u32, count: u32, a: u32, b: u32, c: u32, d: u32, e: u32, f: u32) {
    for_steps!(count, a b c d e f, x y operation made na nb nc nd ne nf => {
        let done = made == target;
        if done || count > 2 && is_reachable(target, count - 1, na, nb, nc, nd, ne, nf) {
            number(if x > y { x } else { y } as u64);
            put(b' ');
            put(if operation == 0 {
                b'+'
            } else if operation == 1 {
                b'-'
            } else if operation == 2 {
                b'*'
            } else {
                b'/'
            });
            put(b' ');
            number(if x > y { y } else { x } as u64);
            say!(' ' '=' ' ');
            number(made as u64);
            line();
            if !done {
                show_steps(target, count - 1, na, nb, nc, nd, ne, nf);
            }
            return;
        }
    });
}

fn solve(target: u32, a: u32, b: u32, c: u32, d: u32, e: u32, f: u32) {
    number(target as u64);
    if is_reachable(target, 6, a, b, c, d, e, f) {
        say!(':');
        line();
        show_steps(target, 6, a, b, c, d, e, f);
    } else {
        say!(':' ' ' 'n' 'o' ' ' 'w' 'a' 'y');
        line();
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    solve(952, 3, 6, 25, 50, 75, 100);
    solve(824, 3, 7, 6, 2, 1, 7);
    solve(987, 1, 1, 2, 2, 3, 3);
    0
}
