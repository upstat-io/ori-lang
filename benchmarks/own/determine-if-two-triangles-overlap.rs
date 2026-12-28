//! Whether two triangles overlap: they do not if one of their six sides has the whole other triangle on its outer side.
//! Places are given in halves, so that all of them are whole numbers. Then counts for how many places of a third
//! triangle that is so.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say};

/// Twice the area of a triangle, below zero if its corners go around in the other direction.
fn area(ax: i64, ay: i64, bx: i64, by: i64, cx: i64, cy: i64) -> i64 {
    (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
}

/// Whether the triangle `d` lies on the outer side of one of the sides of the triangle `a`, whose corners go around in
/// the usual direction. Points on the side itself count as inside if `touching` is true.
fn has_side_between(
    ax: i64,
    ay: i64,
    bx: i64,
    by: i64,
    cx: i64,
    cy: i64,
    dx: i64,
    dy: i64,
    ex: i64,
    ey: i64,
    fx: i64,
    fy: i64,
    touching: bool,
) -> bool {
    let limit = if touching { 0 } else { 1 };
    macro_rules! separates {
        ($px:ident $py:ident $qx:ident $qy:ident) => {
            area($px, $py, $qx, $qy, dx, dy) < limit
                && area($px, $py, $qx, $qy, ex, ey) < limit
                && area($px, $py, $qx, $qy, fx, fy) < limit
        };
    }
    separates!(ax ay bx by) || separates!(bx by cx cy) || separates!(cx cy ax ay)
}

fn overlap(
    ax: i64,
    ay: i64,
    bx: i64,
    by: i64,
    cx: i64,
    cy: i64,
    dx: i64,
    dy: i64,
    ex: i64,
    ey: i64,
    fx: i64,
    fy: i64,
    touching: bool,
) -> bool {
    if area(ax, ay, bx, by, cx, cy) < 0 {
        return overlap(ax, ay, cx, cy, bx, by, dx, dy, ex, ey, fx, fy, touching);
    }
    if area(dx, dy, ex, ey, fx, fy) < 0 {
        return overlap(ax, ay, bx, by, cx, cy, dx, dy, fx, fy, ex, ey, touching);
    }
    !has_side_between(ax, ay, bx, by, cx, cy, dx, dy, ex, ey, fx, fy, touching)
        && !has_side_between(dx, dy, ex, ey, fx, fy, ax, ay, bx, by, cx, cy, touching)
}

fn report(overlap: bool) {
    if overlap {
        say!('y' 'e' 's');
    } else {
        say!('n' 'o');
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    report(overlap(0, 0, 10, 0, 0, 10, 0, 0, 10, 0, 0, 12, true));
    report(overlap(0, 0, 0, 10, 10, 0, 0, 0, 0, 10, 10, 0, true));
    report(overlap(0, 0, 10, 0, 0, 10, -20, 0, -10, 0, -2, 12, true));
    report(overlap(0, 0, 10, 0, 5, 10, 0, 8, 5, -2, 10, 8, true));
    report(overlap(0, 0, 2, 2, 0, 4, 4, 2, 6, 0, 6, 4, true));
    report(overlap(0, 0, 2, 2, 0, 4, 4, 2, 6, -4, 6, 8, true));
    report(overlap(0, 0, 2, 0, 0, 2, 2, 0, 4, 0, 2, 2, true));
    report(overlap(0, 0, 2, 0, 0, 2, 2, 0, 4, 0, 2, 2, false));
    let mut found = 0;
    let mut x = -200;
    while x <= 200 {
        let mut y = -200;
        while y <= 200 {
            found += overlap(0, 0, 90, 10, 40, 70, x, y, x + 60, y + 30, x + 20, y + 80, true) as u64;
            y += 1;
        }
        x += 1;
    }
    number(found);
    line();
    0
}
