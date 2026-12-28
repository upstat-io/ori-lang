//! Calculations with whole numbers of every size: divisors, remainders, dates, checksums, places on a board found with
//! bits, and a picture in fixed-point numbers.
#![expect(unsafe_code, reason = "without the standard library only C can show something")]

unsafe extern "C" {
    safe fn putchar(c: i32) -> i32;
}

fn letter(c: u8) {
    putchar(c as i32);
}

fn show(number: i64) {
    let digits = if number < 0 {
        letter(b'-');
        !(number as u64) + 1
    } else {
        number as u64
    };
    let mut size: u64 = 1;
    while digits / size >= 10 {
        size *= 10;
    }
    while size > 0 {
        letter(b'0' + (digits / size % 10) as u8);
        size /= 10;
    }
}

fn line(one: i64, two: i64, three: i64) {
    show(one);
    letter(b' ');
    show(two);
    letter(b' ');
    show(three);
    letter(b'\n');
}

fn common_divisor(one: u64, other: u64) -> u64 {
    if other == 0 { one } else { common_divisor(other, one % other) }
}

/// Multiplies by adding, so that nothing gets too large.
fn product(mut one: u64, mut other: u64, by: u64) -> u64 {
    let mut result = 0;
    one %= by;
    while other > 0 {
        if other & 1 == 1 {
            result = (result + one) % by;
        }
        one = one * 2 % by;
        other >>= 1;
    }
    result
}

fn power(base: u64, mut times: u64, by: u64) -> u64 {
    let mut result = 1;
    let mut square = base % by;
    while times > 0 {
        if times & 1 == 1 {
            result = product(result, square, by);
        }
        square = product(square, square, by);
        times >>= 1;
    }
    result
}

/// Certain for every number below 3,215,031,751.
fn is_prime(number: u64) -> bool {
    if number < 2 || number % 2 == 0 {
        return number == 2;
    }
    let mut odd = number - 1;
    let mut halved: u32 = 0;
    while odd % 2 == 0 {
        odd /= 2;
        halved += 1;
    }
    let mut base: u64 = 2;
    'bases: while base <= 7 {
        if number == base {
            return true;
        }
        let mut value = power(base, odd, number);
        base += if base == 2 { 1 } else { 2 };
        if value == 1 || value == number - 1 {
            continue;
        }
        let mut round = 1;
        while round < halved {
            value = product(value, value, number);
            if value == number - 1 {
                continue 'bases;
            }
            round += 1;
        }
        return false;
    }
    true
}

fn is_leap(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in(month: u8, year: i32) -> u8 {
    if month == 2 {
        return 28 + is_leap(year) as u8;
    }
    30 + ((month + month / 8) & 1)
}

/// The day of the week, with Monday as 1 and Sunday as 7.
fn weekday(year: i32, month: u8, day: u8) -> i8 {
    let mut days: i32 = (year - 1) * 365 + (year - 1) / 4 - (year - 1) / 100 + (year - 1) / 400;
    let mut passed: u8 = 1;
    while passed < month {
        days += days_in(passed, year) as i32;
        passed += 1;
    }
    let week = (days + day as i32) % 7;
    if week == 0 { 7 } else { week as i8 }
}

/// One byte more in a checksum that sees every change of up to sixteen neighbouring bits.
fn checksum(sum: u16, byte: u8) -> u16 {
    let mut sum = sum ^ ((byte as u16) << 8);
    let mut bit = 0;
    while bit < 8 {
        let is_high = sum & 0x8000 != 0;
        sum <<= 1;
        if is_high {
            sum ^= 0x1021;
        }
        bit += 1;
    }
    sum
}

/// In how many ways queens can stand so that none can reach another, from this row on.
fn queens(size: u32, columns: u32, left: u32, right: u32) -> u32 {
    let all = (1 << size) - 1;
    if columns == all {
        return 1;
    }
    let mut ways = 0;
    let mut free = all & !(columns | left | right);
    while free != 0 {
        let place = free & (!free + 1);
        free ^= place;
        ways += queens(size, columns | place, (left | place) << 1, (right | place) >> 1);
    }
    ways
}

/// How many steps a point takes to leave the picture. The numbers have twelve bits behind the point.
fn escapes(across: i32, down: i32, most: u8) -> u8 {
    let mut x: i32 = 0;
    let mut y: i32 = 0;
    let mut steps: u8 = 0;
    loop {
        let xx = (x * x) >> 12;
        let yy = (y * y) >> 12;
        if xx + yy > 4 << 12 || steps == most {
            break steps;
        }
        y = ((2 * x * y) >> 12) + down;
        x = xx - yy + across;
        steps += 1;
    }
}

fn picture() {
    let mut down: i32 = -4800;
    while down <= 4800 {
        let mut across: i32 = -9000;
        while across <= 3000 {
            let steps = escapes(across, down, 60);
            letter(if steps == 60 {
                b'#'
            } else if steps > 8 {
                b'+'
            } else if steps > 3 {
                b'.'
            } else {
                b' '
            });
            across += 200;
        }
        letter(b'\n');
        down += 480;
    }
}

/// Many values that are needed until the end, and more arguments than there are registers for them.
fn mixed(a: i8, b: u8, c: i16, d: u16, e: i32, f: u32, g: i64, h: u64, i: bool, j: usize) -> i64 {
    let sum = a as i64 + b as i64 - c as i64 + d as i64;
    let shifted = (e >> 3) as i64 ^ ((f << 5) as i64);
    let folded = (g ^ (g >> 31)) & 0xffff_ffff;
    let turned = (h << 13) | (h >> 51);
    let half = if i { j as i64 / 2 } else { -(j as i64) };
    let mut result: i64 = 0;
    let mut round: i64 = 0;
    while round < 10 {
        result = (result ^ (sum + round)) & 0x7fff_ffff;
        result += shifted - folded % (round + 3);
        result ^= (turned >> (round * 4)) as i64 & 0xffff;
        result -= if result & 1 == 0 { half } else { round * e as i64 };
        round += 1;
    }
    result + sum * 3 - (folded >> 7) + half
}

pub fn main() {
    line(
        common_divisor(1_071, 462) as i64,
        power(3, 1_000, 1_000_007) as i64,
        product(1 << 40, 1 << 21, 998_244_353) as i64,
    );
    let mut number: u64 = 2_147_483_647;
    let mut found = 0;
    while found < 3 {
        if is_prime(number) {
            show(number as i64);
            letter(b' ');
            found += 1;
        }
        number -= 2;
    }
    letter(b'\n');

    let mut fridays = 0;
    let mut year = 2_000;
    while year < 2_030 {
        let mut month = 1;
        while month <= 12 {
            fridays += (weekday(year, month, 13) == 5) as i64;
            month += 1;
        }
        year += 1;
    }
    let mut sum: u16 = 0xffff;
    let mut digit = b'1';
    while digit <= b'9' {
        sum = checksum(sum, digit);
        digit += 1;
    }
    line(fridays, sum as i64, queens(8, 0, 0, 0) as i64);
    picture();
    show(mixed(-7, 200, -3_000, 60_000, -70_000, 4_000_000_000, 1 << 50, !0 - 5, true, 99));
    letter(b'\n');
}
