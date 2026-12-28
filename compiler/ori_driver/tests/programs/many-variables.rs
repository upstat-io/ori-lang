//! More variables than the processor has registers, in deep recursions, in loops and on many ways that meet again.
#![no_std]
#![no_main]

mod shared;

use shared::{line, show};

/// Changes each of twelve variables, depending on another one.
macro_rules! mix {
    ($($changed:ident $by:ident $bits:literal)*) => {
        $($changed ^= $by >> $bits;)*
    };
}

/// Each level needs room for twelve variables and not for all the values that they have had.
fn deep(level: u64) -> u64 {
    if level == 0 {
        return 0;
    }
    let mut a = level * 1;
    let mut b = level * 2;
    let mut c = level * 3;
    let mut d = level * 4;
    let mut e = level * 5;
    let mut f = level * 6;
    let mut g = level * 7;
    let mut h = level * 8;
    let mut i = level * 9;
    let mut j = level * 10;
    let mut k = level * 11;
    let mut l = level * 12;
    if level & 1 != 0 {
        mix!(a d 1 b k 2 c f 3 d a 4 e h 5 f c 1 g j 2 h e 3 i l 4 j g 5 k b 1 l i 2);
    }
    if level & 2 != 0 {
        mix!(l a 1 k b 2 j c 3 i d 4 h e 5 g f 1 f g 2 e h 3 d i 4 c j 5 b k 1 a l 2);
    }
    if level & 4 != 0 {
        mix!(a d 1 b k 2 c f 3 d a 4 e h 5 f c 1 g j 2 h e 3 i l 4 j g 5 k b 1 l i 2);
    }
    if level & 8 != 0 {
        mix!(l a 1 k b 2 j c 3 i d 4 h e 5 g f 1 f g 2 e h 3 d i 4 c j 5 b k 1 a l 2);
    }
    if level & 16 != 0 {
        mix!(a d 1 b k 2 c f 3 d a 4 e h 5 f c 1 g j 2 h e 3 i l 4 j g 5 k b 1 l i 2);
    }
    if level & 32 != 0 {
        mix!(l a 1 k b 2 j c 3 i d 4 h e 5 g f 1 f g 2 e h 3 d i 4 c j 5 b k 1 a l 2);
    }
    if level & 64 != 0 {
        mix!(a d 1 b k 2 c f 3 d a 4 e h 5 f c 1 g j 2 h e 3 i l 4 j g 5 k b 1 l i 2);
    }
    if level & 128 != 0 {
        mix!(l a 1 k b 2 j c 3 i d 4 h e 5 g f 1 f g 2 e h 3 d i 4 c j 5 b k 1 a l 2);
    }
    deep(level - 1) ^ a ^ b ^ c ^ d ^ e ^ f ^ g ^ h ^ i ^ j ^ k ^ l
}

/// A round of ChaCha20 on sixteen numbers. In each round some of them change places as well.
fn stirred(rounds: u32) -> u32 {
    let mut round = 0;
    let mut a = 0x6170_7865u32;
    let mut b = 0x3320_646eu32;
    let mut c = 0x7962_2d32u32;
    let mut d = 0x6b20_6574u32;
    let mut e = 0x0302_0100u32;
    let mut f = 0x0706_0504u32;
    let mut g = 0x0b0a_0908u32;
    let mut h = 0x0f0e_0d0cu32;
    let mut i = 0x1312_1110u32;
    let mut j = 0x1716_1514u32;
    let mut k = 0x1b1a_1918u32;
    let mut l = 0x1f1e_1d1cu32;
    let mut m = 1u32;
    let mut n = 0x0900_0000u32;
    let mut o = 0x4a00_0000u32;
    let mut p = 0u32;
    macro_rules! quarter {
        ($a:ident $b:ident $c:ident $d:ident) => {
            $a = add($a, $b);
            $d = turn($d ^ $a, 16);
            $c = add($c, $d);
            $b = turn($b ^ $c, 12);
            $a = add($a, $b);
            $d = turn($d ^ $a, 8);
            $c = add($c, $d);
            $b = turn($b ^ $c, 7);
        };
    }
    while round < rounds {
        quarter!(a e i m);
        quarter!(b f j n);
        quarter!(c g k o);
        quarter!(d h l p);
        quarter!(a f k p);
        quarter!(b g l m);
        quarter!(c h i n);
        quarter!(d e j o);
        let first = a;
        a = b;
        b = c;
        c = d;
        d = first;
        round += 1;
    }
    a ^ b ^ c ^ d ^ e ^ f ^ g ^ h ^ i ^ j ^ k ^ l ^ m ^ n ^ o ^ p
}

fn turn(number: u32, by: u32) -> u32 {
    number << by | number >> 32 - by
}

/// Adds without a check for overflow.
fn add(a: u32, b: u32) -> u32 {
    (a as u64 + b as u64) as u32
}

/// Leaves a block, a round or a loop at one of many places, at each of them after other variables have changed.
fn ways_out(at: u32) -> u32 {
    let mut a = at ^ 1;
    let mut b = at ^ 2;
    let mut c = at ^ 3;
    let mut d = at ^ 4;
    let mut e = at ^ 5;
    let mut f = at ^ 6;
    let mut g = at ^ 7;
    let mut h = at ^ 8;
    let mut i = at ^ 9;
    let mut j = at ^ 10;
    let mut k = at ^ 11;
    let mut l = at ^ 12;
    let mut m = at ^ 13;
    let mut n = at ^ 14;
    let mut o = at ^ 15;
    let mut p = at ^ 16;
    let mut round = 0;
    'rounds: while round < 4 {
        round += 1;
        'block: {
            a += 1;
            if at == 1 {
                break 'block;
            }
            b += c;
            if at == 2 {
                continue 'rounds;
            }
            c ^= d << 1;
            if at == 3 {
                break 'rounds;
            }
            d += 1;
            if at == 4 && round == 2 {
                break 'block;
            }
            e ^= a;
            loop {
                f += 1;
                if at == 5 {
                    break 'block;
                }
                g ^= f;
                if at == 6 {
                    continue 'rounds;
                }
                h += 1;
                if at == 7 {
                    break;
                }
                i ^= h >> 1;
                if f & 3 == round {
                    break 'rounds;
                }
                j += 1;
                if f & 1 == 0 {
                    break;
                }
                k ^= j;
            }
            l += 1;
            if at == 8 {
                break 'block;
            }
            m ^= l;
        }
        if at == 9 {
            n += 1;
        } else if at == 10 {
            o += 1;
        } else if at == 11 {
            p += 1;
        } else if at == 12 {
            n ^= o;
        } else if at == 13 {
            o ^= p;
        } else if at == 14 {
            p ^= n;
        } else {
            a ^= p;
        }
    }
    let first = a ^ b << 1 ^ c << 2 ^ d << 3 ^ e << 4 ^ f << 5 ^ g << 6 ^ h << 7;
    first ^ i << 8 ^ j << 9 ^ k << 10 ^ l << 11 ^ m << 12 ^ n << 13 ^ o << 14 ^ p << 15
}

/// Every part of a condition changes another variable, also where the answer is known before the end.
fn conditions(at: u32) -> u32 {
    let mut a = at;
    let mut b = at + 1;
    let mut c = at + 2;
    let mut d = at + 3;
    let mut e = at + 4;
    let mut f = at + 5;
    let mut g = at + 6;
    let mut h = at + 7;
    let mut i = at + 8;
    let mut j = at + 9;
    let mut k = at + 10;
    let mut l = at + 11;
    let mut m = at + 12;
    let mut n = at + 13;
    let is_all = {
        a += 1;
        a > 1
    } && {
        b ^= a;
        b != 1
    } && {
        c += b;
        c != 7
    } && ({
        d ^= c;
        d < 5
    } || {
        e += d;
        e & 1 == 0
    } || {
        f ^= e;
        f & 2 == 0
    }) && {
        g += f;
        g & 4 == 0
    } && {
        h ^= g;
        h & 8 == 0
    } && {
        i += h;
        i & 1 == 0
    };
    if is_all {
        j ^= i;
    } else {
        k += i;
    }
    if at & 1 == 0 || {
        l ^= k;
        l & 1 == 0
    } {
        m += l;
        n ^= m;
    }
    a ^ b << 1 ^ c << 2 ^ d << 3 ^ e << 4 ^ f << 5 ^ g << 6 ^ h << 7 ^ i << 8 ^ j << 9 ^ k << 10 ^ l << 11 ^ m << 12 ^ n
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(deep(5_000) as i64);
    line();
    show(stirred(20) as i64);
    line();
    let mut at = 0;
    while at < 20 {
        show(ways_out(at) as i64);
        show(conditions(at) as i64);
        at += 1;
    }
    line();
    0
}
