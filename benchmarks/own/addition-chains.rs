//! The shortest ways to reach a number from one by adding numbers that have come up before, how many of them use the
//! last number in every step, how many do not, and an example of each. A chain is kept in two words with ten bits for
//! each number.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say};

fn member(low: u64, high: u64, index: u64) -> u64 {
    if index < 6 { low >> (index * 10) & 1023 } else { high >> ((index - 6) * 10) & 1023 }
}

fn show(low: u64, high: u64, length: u64) {
    say!('(');
    let mut index = 0;
    while index <= length {
        if index > 0 {
            say!(' ');
        }
        number(member(low, high, index));
        index += 1;
    }
    say!(')' ' ');
}

/// Counts the chains that go on from this one and reach the target after `length` steps. `plain` says whether every
/// step so far used the number before it, and only chains of the kind that is asked for are counted.
fn count(low: u64, high: u64, at: u64, length: u64, target: u64, plain: bool, wanted: bool, mut found: u64) -> u64 {
    let last = member(low, high, at);
    if at == length {
        if last == target && plain == wanted {
            if found == 0 {
                show(low, high, length);
            }
            return found + 1;
        }
        return found;
    }
    // Doubling in every step that is left is the fastest way up.
    if last >= target || last << (length - at) < target {
        return found;
    }
    // Sums that are larger come first. The same sum counts once, and as a plain step if it can be one.
    let mut sum = 2 * last;
    while sum > last {
        let mut possible = false;
        let mut uses_last = false;
        let mut i = 0;
        while i <= at {
            let first = member(low, high, i);
            let mut j = i;
            while j <= at {
                if first + member(low, high, j) == sum {
                    possible = true;
                    uses_last |= j == at;
                }
                j += 1;
            }
            i += 1;
        }
        if possible && sum <= target && (uses_last || !wanted) {
            let next = at + 1;
            let next_low = if next < 6 { low | sum << (next * 10) } else { low };
            let next_high = if next < 6 { high } else { high | sum << ((next - 6) * 10) };
            found = count(next_low, next_high, next, length, target, plain && uses_last, wanted, found);
        }
        sum -= 1;
    }
    found
}

fn report(target: u64) {
    number(target);
    line();
    say!(' ' 'p' 'l' 'a' 'i' 'n' ':' ' ');
    let mut length = 1;
    // The shortest chain of all may be one of either kind, but for numbers as small as these the plain ones suffice.
    loop {
        let plain = count(1, 0, 0, length, target, true, true, 0);
        if plain > 0 {
            number(plain);
            line();
            say!(' ' 'o' 't' 'h' 'e' 'r' ':' ' ');
            number(count(1, 0, 0, length, target, true, false, 0));
            line();
            say!(' ' 's' 't' 'e' 'p' 's' ':' ' ');
            number(length);
            line();
            return;
        }
        length += 1;
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    report(7);
    report(14);
    report(19);
    report(21);
    report(29);
    report(32);
    report(42);
    report(64);
    report(47);
    0
}
