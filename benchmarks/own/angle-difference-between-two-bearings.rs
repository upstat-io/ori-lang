//! By what angle one bearing has to turn to become another, between -180 and 180 degrees. The angles are whole numbers
//! of the thirteenth decimal place, so nothing is rounded.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put};

fn difference(from: i64, to: i64) -> i64 {
    let circle = 3_600_000_000_000_000;
    // The angles may have gone around many times.
    let turn = (to % circle - from % circle) % circle;
    if turn > circle / 2 {
        turn - circle
    } else if turn < -circle / 2 {
        turn + circle
    } else {
        turn
    }
}

/// Without the zeros at the end.
fn show(angle: i64) {
    if angle < 0 {
        put(b'-');
    }
    let size = if angle < 0 { -angle } else { angle } as u64;
    let one = 10_000_000_000_000;
    number(size / one);
    let mut rest = size % one;
    if rest > 0 {
        put(b'.');
    }
    let mut place = one / 10;
    while rest > 0 {
        put(b'0' + (rest / place) as u8);
        rest %= place;
        place /= 10;
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(difference(20_0000000000000, 45_0000000000000));
    show(difference(-45_0000000000000, 45_0000000000000));
    show(difference(-85_0000000000000, 90_0000000000000));
    show(difference(-95_0000000000000, 90_0000000000000));
    show(difference(-45_0000000000000, 125_0000000000000));
    show(difference(-45_0000000000000, 145_0000000000000));
    show(difference(29_4803000000000, -88_6381000000000));
    show(difference(-78_3251000000000, -159_0360000000000));
    show(difference(-70099_7423381093800, 29840_6743787672300));
    show(difference(-165313_6666297357000, 33693_9894517456000));
    show(difference(1174_8380510598456, -154146_6649012475700));
    show(difference(60175_7730679554600, 42213_0719235437300));
    0
}
