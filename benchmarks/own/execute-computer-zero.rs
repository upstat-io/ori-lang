//! A machine with 32 bytes of memory, one register and eight instructions, and what five programs leave in its register.
//! Programs change themselves while they run. The memory is held in four words.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, space};

/// The register when the program stops. An instruction has three bits, and five for a place in the memory.
fn run(mut a: u64, mut b: u64, mut c: u64, mut d: u64) -> u64 {
    let mut register = 0;
    let mut next = 0;
    loop {
        macro_rules! load {
            ($address:expr) => {{
                let address = $address;
                let word = if address < 8 {
                    a
                } else if address < 16 {
                    b
                } else if address < 24 {
                    c
                } else {
                    d
                };
                word >> (address % 8 * 8) & 255
            }};
        }
        let code = load!(next);
        next = (next + 1) % 32;
        let operation = code >> 5;
        let address = code & 31;
        if operation == 0 {
            // Nothing to do.
        } else if operation == 1 {
            register = load!(address);
        } else if operation == 2 {
            let place = address % 8 * 8;
            let hole = !(255 << place);
            let value = register << place;
            if address < 8 {
                a = a & hole | value;
            } else if address < 16 {
                b = b & hole | value;
            } else if address < 24 {
                c = c & hole | value;
            } else {
                d = d & hole | value;
            }
        } else if operation == 3 {
            register = (register + load!(address)) & 255;
        } else if operation == 4 {
            register = (register + 256 - load!(address)) & 255;
        } else if operation == 5 {
            if register == 0 {
                next = address;
            }
        } else if operation == 6 {
            next = address;
        } else {
            return register;
        }
    }
}

macro_rules! code {
    ((NOP $address:literal)) => {
        $address
    };
    ((LDA $address:literal)) => {
        1 << 5 | $address
    };
    ((STA $address:literal)) => {
        2 << 5 | $address
    };
    ((ADD $address:literal)) => {
        3 << 5 | $address
    };
    ((SUB $address:literal)) => {
        4 << 5 | $address
    };
    ((BRZ $address:literal)) => {
        5 << 5 | $address
    };
    ((JMP $address:literal)) => {
        6 << 5 | $address
    };
    ((STP $address:literal)) => {
        7 << 5 | $address
    };
    ($value:literal) => {
        $value
    };
}

/// Up to eight bytes of a program, the first of them at the lower end.
macro_rules! word {
    ($($byte:tt)*) => {{
        let mut word: u64 = 0;
        let mut place = 0;
        $(
            word |= code!($byte) << place;
            place += 8;
        )*
        let _ = place;
        word
    }};
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    // 2 + 2
    number(run(word!((LDA 3) (ADD 4) (STP 0) 2 2), 0, 0, 0));
    space();
    // 7 * 8, as a sum
    let first = word!((LDA 12) (ADD 10) (STA 12) (LDA 11) (SUB 13) (STA 11) (BRZ 8) (JMP 0));
    let second = word!((LDA 12) (STP 0) 8 7 0 1);
    number(run(first, second, 0, 0));
    space();
    // A Fibonacci number
    number(run(
        word!((LDA 14) (STA 15) (ADD 13) (STA 14) (LDA 15) (STA 13) (LDA 16) (SUB 17)),
        word!((BRZ 11) (STA 16) (JMP 0) (LDA 14) (STP 0) 1 1 0),
        word!(8 1),
        0,
    ));
    space();
    // The last value of a linked list, found by changing the addresses in the program
    number(run(
        word!((LDA 13) (ADD 15) (STA 5) (ADD 16) (STA 7) (NOP 0) (STA 14) (NOP 0)),
        word!((BRZ 11) (STA 15) (JMP 0) (LDA 14) (STP 0) (LDA 0) 0 28),
        word!(1 0 0 0 6 0 2 26),
        word!(5 20 3 30 1 22 4 24),
    ));
    space();
    // The prisoner's dilemma, against a player who does what the other did last
    number(run(
        word!(0 0 (STP 0) (NOP 0) (LDA 3) (SUB 29) (BRZ 18) (LDA 3)),
        word!((STA 29) (BRZ 14) (LDA 1) (ADD 31) (STA 1) (JMP 2) (LDA 0) (ADD 31)),
        word!((STA 0) (JMP 2) (LDA 3) (STA 29) (LDA 1) (ADD 30) (ADD 3) (STA 1)),
        word!((LDA 0) (ADD 30) (ADD 3) (STA 0) (JMP 2) 0 1 3),
    ));
    line();
    let mut times = 0;
    let mut sum = 0;
    while times < 100_000 {
        // Another number in place of the 7 each time.
        sum += run(first, second & !(255 << 24) | (times % 31 + 1) << 24, 0, 0);
        times += 1;
    }
    number(sum);
    line();
    0
}
