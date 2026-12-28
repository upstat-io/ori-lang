//! In how many ways a rectangle can be cut along its squares into two pieces of the same shape, for all sizes up to 9 by
//! 9. A cut leads through the middle, and its two halves are the same line turned around the middle by half a turn. So
//! it is enough to follow one half from the middle to the border.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say};

/// Counts the ways on from this corner to the border. A corner and its twin on the other side of the middle are visited
/// together and share one bit of `visited`.
fn ways(row: u32, column: u32, height: u32, width: u32, visited: u64) -> u32 {
    if row == 0 || row == height || column == 0 || column == width {
        return 1;
    }
    let last = (height + 1) * (width + 1) - 1;
    let corner = row * (width + 1) + column;
    let bit = 1 << if corner < last - corner { corner } else { last - corner };
    if visited & bit != 0 {
        return 0;
    }
    let visited = visited | bit;
    ways(row - 1, column, height, width, visited)
        + ways(row + 1, column, height, width, visited)
        + ways(row, column - 1, height, width, visited)
        + ways(row, column + 1, height, width, visited)
}

fn cuts(height: u32, width: u32) -> u32 {
    if height % 2 == 1 {
        // The middle has to lie on a line between two rows. The other side is even, or there is no cut at all.
        return cuts(width, height);
    }
    // With an odd width the middle lies halfway between two corners. Then the cut begins with the line between them, and
    // the way on from one of them is the whole answer. Otherwise each cut is found twice, once from each of its ends.
    let found = ways(height / 2, (width + 1) / 2, height, width, 0);
    if width % 2 == 1 { found } else { found / 2 }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut height = 1;
    while height <= 9 {
        let mut width = 0;
        while width < height {
            width += 1;
            if height % 2 == 1 && width % 2 == 1 {
                continue;
            }
            number(height as u64);
            say!(' ' 'x' ' ');
            number(width as u64);
            say!(':' ' ');
            number(cuts(height, width) as u64);
            line();
        }
        height += 1;
    }
    0
}
