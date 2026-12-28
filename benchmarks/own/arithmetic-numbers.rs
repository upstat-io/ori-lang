//! Numbers whose divisors have a whole number as their average: the first hundred, then the 1,000th, the 10,000th and
//! the 100,000th, each with how many of the numbers up to there are neither prime nor one.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, right, say};

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut composite = 0;
    let mut candidate: u32 = 0;
    while found < 100_000 {
        candidate += 1;
        let mut count = 0;
        let mut sum = 0;
        let mut divisor = 1;
        while divisor * divisor < candidate {
            if candidate % divisor == 0 {
                count += 2;
                sum += divisor + candidate / divisor;
            }
            divisor += 1;
        }
        if divisor * divisor == candidate {
            count += 1;
            sum += divisor;
        }
        if sum % count != 0 {
            continue;
        }
        found += 1;
        composite += (count > 2) as u32;
        if found <= 100 {
            right(candidate as u64, 4);
            if found % 10 == 0 {
                line();
            }
        } else if found == 1_000 || found == 10_000 || found == 100_000 {
            number(found);
            say!(':' ' ');
            number(candidate as u64);
            say!(',' ' ');
            number(composite as u64);
            say!(' ' 'c' 'o' 'm' 'p' 'o' 's' 'i' 't' 'e');
            line();
        }
    }
    0
}
