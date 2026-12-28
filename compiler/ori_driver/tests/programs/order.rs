//! In which order the parts of an expression run, and which of them do not run at all.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, show};

/// Leaves a trace of when it ran.
fn trace(value: i32) -> i32 {
    show(value as i64);
    value
}

fn yes(name: u8) -> bool {
    put(name);
    true
}

fn no(name: u8) -> bool {
    put(name);
    false
}

fn three(a: i32, b: i32, c: i32) -> i32 {
    a * 100 + b * 10 + c
}

fn operands() {
    trace(three(trace(1), trace(2), trace(3)));
    trace(trace(4) - trace(5) * trace(6));
    let mut held = 10;
    // The right side runs first, and then the variable is read.
    held += {
        held = 20;
        trace(1)
    };
    trace(held);
    held = held + {
        held = 5;
        1
    };
    trace(held);
    line();
}

fn conditions() {
    if yes(b'a') && no(b'b') && yes(b'c') || no(b'd') || yes(b'e') && yes(b'f') {
        put(b'!');
    }
    let kept = no(b'g') || no(b'h');
    let turned = !(yes(b'i') & no(b'j')) ^ yes(b'k');
    show(kept as i64 * 2 + turned as i64);
    while yes(b'l') && no(b'm') {}
    line();
}

fn ways_out(limit: i32) -> i32 {
    let mut rounds = 0;
    let found = 'outer: loop {
        rounds += 1;
        let mut inner = 0;
        while inner < 10 {
            inner += 1;
            if inner == 3 {
                continue;
            }
            if inner * rounds > limit {
                break 'outer inner * 100 + rounds;
            }
            if inner == 7 && rounds % 2 == 0 {
                continue 'outer;
            }
        }
        if rounds > 50 {
            return -1;
        }
    };
    let part = 'part: {
        if found % 2 == 0 {
            break 'part 1;
        }
        if found % 3 == 0 {
            break 'part 2;
        }
        3
    };
    found * 10 + part
}

/// A variable gets its first value in one of three places. One lies before a loop, one inside, and one behind it.
fn first_value(limit: i32) -> i32 {
    let mut rounds = 0;
    let found = 'found: {
        if limit % 2 == 0 {
            if limit < 3 {
                break 'found trace(30);
            }
            rounds = 1;
        }
        while rounds < limit {
            rounds += 1;
            if rounds * rounds > limit {
                break 'found trace(rounds);
            }
            if rounds == 9 {
                break;
            }
        }
        31
    };
    found * 10 + rounds
}

fn early(value: i32) -> i32 {
    let half = if value > 100 { return trace(value) } else { value / 2 };
    let unset;
    if half > 10 {
        unset = 1;
    } else if half > 5 {
        unset = 2;
    } else {
        return three(return half, 1, 2);
    }
    let shadowed = unset;
    let shadowed = shadowed + {
        let shadowed = shadowed * 10;
        shadowed
    };
    shadowed + half
}

/// Whatever is done with a value that never comes is never done.
#[allow(unreachable_code)]
fn never_there(which: i32) -> i32 {
    if which == 0 {
        !return trace(10)
    }
    if which == 1 {
        return (return trace(11)) as i32;
    }
    if which == 2 && (return trace(12)) == (return trace(13)) {
        trace(14);
    }
    let kept = {
        let never = if which == 3 { return trace(15) } else { trace(16) };
        never + 1
    };
    kept + trace(return kept)
}

/// An operator that never gets its right side never looks at its left one, not even at one that others cannot compare.
#[allow(unreachable_code, unused_must_use)]
fn never_compared(which: i32) -> bool {
    if which == 0 {
        return trace(20) < return trace(21) == 21;
    }
    if which == 1 {
        nothing() >= return yes(b'n');
    }
    let kept = which as u8;
    while which == 2 {
        kept != loop {
            return no(b'o');
        };
    }
    (which == 3 && kept == return yes(b'p')) == yes(b'q')
}

fn nothing() {}

fn takes_nothing(before: i32, _nothing: (), after: i32) -> i32 {
    before - after
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    operands();
    conditions();
    let mut limit = 0;
    while limit < 700 {
        show(ways_out(limit) as i64);
        limit += 37;
    }
    line();
    show(first_value(2) as i64);
    show(first_value(5) as i64);
    show(first_value(90) as i64);
    line();
    show(early(101) as i64);
    show(early(30) as i64);
    show(early(14) as i64);
    show(early(3) as i64);
    line();
    let mut which = 0;
    while which < 5 {
        show(never_there(which) as i64);
        which += 1;
    }
    line();
    which = 0;
    while which < 5 {
        show(never_compared(which) as i64);
        which += 1;
    }
    line();
    show(takes_nothing(trace(9), nothing(), trace(4)) as i64);
    let unit = nothing();
    let _ = takes_nothing(1, unit, { put(b'x'); 1 });
    line();
    number({ let block = 7; block + 1 });
    line();
    3
}
