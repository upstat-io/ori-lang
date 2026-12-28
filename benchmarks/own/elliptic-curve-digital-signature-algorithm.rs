//! Signs messages with an elliptic curve and checks the signatures, on curves that are far too small to be safe: one
//! message on each of four curves, and 200 on the largest, where a change of the message or of the signature has to be
//! noticed each time.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say, space};

/// Neither a point nor a pair of numbers below 2^31.
fn nothing() -> u64 {
    0xffff_ffff_ffff_ffff
}

fn pair(first: i64, second: i64) -> u64 {
    (first as u64) << 32 | second as u64
}

fn first(pair: u64) -> i64 {
    (pair >> 32) as i64
}

fn second(pair: u64) -> i64 {
    (pair & 0xffff_ffff) as i64
}

fn modulo(value: i64, modulus: i64) -> i64 {
    let rest = value % modulus;
    if rest < 0 { rest + modulus } else { rest }
}

/// The number whose product with this one leaves 1, by Euclid's algorithm.
fn inverse(value: i64, modulus: i64) -> i64 {
    let mut rest = modulus;
    let mut next_rest = modulo(value, modulus);
    let mut factor = 0;
    let mut next_factor = 1;
    while next_rest != 0 {
        let quotient = rest / next_rest;
        let after = rest - quotient * next_rest;
        rest = next_rest;
        next_rest = after;
        let after = factor - quotient * next_factor;
        factor = next_factor;
        next_factor = after;
    }
    modulo(factor, modulus)
}

/// The third point on the line through two points of the curve, mirrored. A point is a pair of numbers.
fn sum(p: u64, q: u64, a: i64, modulus: i64) -> u64 {
    if p == nothing() {
        return q;
    }
    if q == nothing() {
        return p;
    }
    let rise;
    let run;
    if first(p) != first(q) {
        rise = second(p) - second(q);
        run = first(p) - first(q);
    } else if second(p) == second(q) && second(p) != 0 {
        rise = 3 * (first(p) * first(p) % modulus) + a;
        run = 2 * second(p);
    } else {
        return nothing();
    }
    let slope = modulo(rise, modulus) * inverse(run, modulus) % modulus;
    let x = modulo(slope * slope - first(p) - first(q), modulus);
    pair(x, modulo(slope * modulo(first(p) - x, modulus) - second(p), modulus))
}

fn multiple(mut times: i64, point: u64, a: i64, modulus: i64) -> u64 {
    let mut result = nothing();
    let mut doubled = point;
    while times > 0 {
        if times & 1 == 1 {
            result = sum(result, doubled, a, modulus);
        }
        doubled = sum(doubled, doubled, a, modulus);
        times >>= 1;
    }
    result
}

/// `chance` must not be used twice and must stay unknown. Gives nothing if another one has to be tried.
fn sign(message: i64, secret: i64, chance: i64, a: i64, modulus: i64, base: u64, order: i64) -> u64 {
    let c = first(multiple(chance, base, a, modulus)) % order;
    let d = inverse(chance, order) * ((message + secret * c % order) % order) % order;
    if c == 0 || d == 0 { nothing() } else { pair(c, d) }
}

fn is_valid(signature: u64, message: i64, key: u64, a: i64, modulus: i64, base: u64, order: i64) -> bool {
    let c = first(signature);
    let d = second(signature);
    if c < 1 || c >= order || d < 1 || d >= order {
        return false;
    }
    let h = inverse(d, order);
    let one = multiple(message % order * h % order, base, a, modulus);
    let other = multiple(c * h % order, key, a, modulus);
    let point = sum(one, other, a, modulus);
    point != nothing() && first(point) % order == c
}

fn say_whether(yes: bool) {
    if yes {
        say!('v' 'a' 'l' 'i' 'd' ' ');
    } else {
        say!('i' 'n' 'v' 'a' 'l' 'i' 'd' ' ');
    }
}

fn report(a: i64, modulus: i64, x: i64, y: i64, order: i64, secret: i64, chance: i64) {
    let base = pair(x, y);
    let key = multiple(secret, base, a, modulus);
    let message = 0x789a_bcde;
    let signature = sign(message, secret, chance, a, modulus, base, order);
    number(first(key) as u64);
    space();
    number(second(key) as u64);
    space();
    number(first(signature) as u64);
    space();
    number(second(signature) as u64);
    space();
    say_whether(is_valid(signature, message, key, a, modulus, base, order));
    say_whether(is_valid(signature, message + 1, key, a, modulus, base, order));
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    report(355, 1_073_741_789, 13_693, 10_088, 1_073_807_281, 509_100_772, 201_001_322);
    report(0, 67_096_021, 6_580, 779, 16_769_911, 5_061_212, 1_002_113);
    report(-3, 877_073, 0, 1, 878_159, 200_321, 7_731);
    report(0, 22_651, 63, 30, 151, 37, 90);

    let order = 1_073_807_281;
    let base = pair(13_693, 10_088);
    let mut state = 1;
    let mut valid = 0;
    let mut fooled = 0;
    let mut round = 0;
    while round < 200 {
        state = state * 16_807 % 0x7fff_ffff;
        let secret = state % (order - 1) + 1;
        state = state * 16_807 % 0x7fff_ffff;
        let chance = state % (order - 1) + 1;
        state = state * 16_807 % 0x7fff_ffff;
        let message = state;
        let key = multiple(secret, base, 355, 1_073_741_789);
        let signature = sign(message, secret, chance, 355, 1_073_741_789, base, order);
        valid += is_valid(signature, message, key, 355, 1_073_741_789, base, order) as u64;
        fooled += is_valid(signature, message ^ 1 << (round % 30), key, 355, 1_073_741_789, base, order) as u64;
        fooled += is_valid(signature ^ 1 << (round % 30), message, key, 355, 1_073_741_789, base, order) as u64;
        round += 1;
    }
    number(valid);
    say!(' ' 'v' 'a' 'l' 'i' 'd' ',' ' ');
    number(fooled);
    say!(' ' 'f' 'o' 'o' 'l' 'e' 'd');
    line();
    0
}
