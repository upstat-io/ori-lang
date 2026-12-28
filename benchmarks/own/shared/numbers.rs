//! Sums on whole numbers.

/// How many digits a number has.
pub fn digits(mut value: u64, base: u64) -> u64 {
    let mut count = 1;
    while value >= base {
        value /= base;
        count += 1;
    }
    count
}

pub fn digit_sum(mut value: u64, base: u64) -> u64 {
    let mut sum = 0;
    while value > 0 {
        sum += value % base;
        value /= base;
    }
    sum
}

/// The number with its digits in the opposite order.
pub fn reversed(mut value: u64, base: u64) -> u64 {
    let mut result = 0;
    while value > 0 {
        result = result * base + value % base;
        value /= base;
    }
    result
}

pub fn power(base: u64, exponent: u64) -> u64 {
    let mut result = 1;
    let mut left = exponent;
    while left > 0 {
        result *= base;
        left -= 1;
    }
    result
}

/// The remainder of a power. The modulus must be below 2^32, so that no product overflows.
pub fn power_modulo(mut base: u64, mut exponent: u64, modulus: u64) -> u64 {
    let mut result = 1 % modulus;
    base %= modulus;
    while exponent > 0 {
        if exponent & 1 == 1 {
            result = result * base % modulus;
        }
        base = base * base % modulus;
        exponent >>= 1;
    }
    result
}

/// The largest number whose square is not above this one.
pub fn square_root(value: u64) -> u64 {
    if value < 2 {
        return value;
    }
    let mut root = value / 2 + 1;
    loop {
        let better = (root + value / root) / 2;
        if better >= root {
            break root;
        }
        root = better;
    }
}

pub fn greatest_common_divisor(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let rest = a % b;
        a = b;
        b = rest;
    }
    a
}

/// The smallest divisor above one, which is always a prime. One has none and gives itself.
pub fn smallest_factor(value: u64) -> u64 {
    if value % 2 == 0 {
        return 2;
    }
    if value % 3 == 0 {
        return 3;
    }
    // All other primes lie next to a multiple of six.
    let mut factor = 5;
    let mut step = 2;
    while factor * factor <= value {
        if value % factor == 0 {
            return factor;
        }
        factor += step;
        step = 6 - step;
    }
    value
}

pub fn is_prime(value: u64) -> bool {
    value > 1 && smallest_factor(value) == value
}

pub fn next_prime(after: u64) -> u64 {
    let mut candidate = after + 1;
    while !is_prime(candidate) {
        candidate += 1;
    }
    candidate
}

/// The sum of all divisors, the number itself among them.
pub fn divisor_sum(value: u64) -> u64 {
    let mut sum = 0;
    let mut divisor = 1;
    while divisor * divisor < value {
        if value % divisor == 0 {
            sum += divisor + value / divisor;
        }
        divisor += 1;
    }
    if divisor * divisor == value { sum + divisor } else { sum }
}
