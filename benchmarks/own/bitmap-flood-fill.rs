//! Fills an area of a picture from one point until its borders stop it. The picture has 16 rows, and a row is a word
//! with a bit for each of its 64 points, so all points of the area grow by one in every direction at once. Shows a ring
//! that is filled from its middle and from outside, and then fills 2,000 pictures with walls at random places.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put};

/// The points of a row that no color can get to.
fn wall(picture: u64, row: u64) -> u64 {
    if picture == 0 {
        // A ring. The points of a row are half as far apart as the rows are.
        let mut points = 0;
        let mut column = 0;
        while column < 64 {
            let x = column as i64 - 32;
            let y = 2 * row as i64 - 15;
            let distance = x * x + y * y;
            points |= ((distance > 90 && distance < 180) as u64) << column;
            column += 1;
        }
        return points;
    }
    // Three of eight points on average, so that the way around the walls is often long.
    let mut state = (picture * 131 + row * 7 + 1) * 0x5851_f42d % 0x7fff_ffff;
    macro_rules! random_word {
        () => {{
            let mut word = 0;
            let mut part = 0;
            while part < 4 {
                state = state * 16_807 % 0x7fff_ffff;
                word = word << 16 | state >> 8 & 0xffff;
                part += 1;
            }
            word
        }};
    }
    random_word!() & (random_word!() | random_word!())
}

/// How many points get the color. The start is a bit of a row.
fn fill(picture: u64, start_row: u64, start: u64, shown: bool) -> u64 {
    macro_rules! with_rows {
        ($($row:ident $free:ident $index:literal $above:tt $below:tt;)+) => {
            $(
                let $free = !wall(picture, $index);
                let mut $row = if start_row == $index { start & $free } else { 0 };
            )+
            loop {
                let mut grown = 0;
                $(
                    let next = ($row | $row << 1 | $row >> 1 | $above | $below) & $free;
                    grown |= next ^ $row;
                    $row = next;
                )+
                if grown == 0 {
                    break;
                }
            }
            let mut points = 0;
            $(
                let mut place = 0;
                while place < 64 {
                    let filled = $row >> place & 1;
                    points += filled;
                    if shown {
                        put(if filled == 1 {
                            b'o'
                        } else if $free >> place & 1 == 1 {
                            b'.'
                        } else {
                            b'#'
                        });
                    }
                    place += 1;
                }
                if shown {
                    line();
                }
            )+
            return points;
        };
    }
    // Above the first row and below the last there is nothing.
    with_rows!(
        a free_a 0 0 b;
        b free_b 1 a c;
        c free_c 2 b d;
        d free_d 3 c e;
        e free_e 4 d f;
        f free_f 5 e g;
        g free_g 6 f h;
        h free_h 7 g i;
        i free_i 8 h j;
        j free_j 9 i k;
        k free_k 10 j l;
        l free_l 11 k m;
        m free_m 12 l n;
        n free_n 13 m o;
        o free_o 14 n p;
        p free_p 15 o 0;
    );
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    number(fill(0, 8, 1 << 32, true));
    line();
    number(fill(0, 0, 1, true));
    line();
    let mut points = 0;
    let mut picture = 1;
    while picture <= 2000 {
        points += fill(picture, 8, 0xff << 28, false);
        picture += 1;
    }
    number(points);
    line();
    0
}
