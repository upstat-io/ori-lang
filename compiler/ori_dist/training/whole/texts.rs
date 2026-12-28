//! What can be done with texts: ciphers, codes of different length, numbers in words and in Roman letters, and lines that
//! are broken at a width. It has tables, matches with many arms, and patterns over slices.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;

const ROMAN: [(u16, &str); 13] = [
    (1000, "M"),
    (900, "CM"),
    (500, "D"),
    (400, "CD"),
    (100, "C"),
    (90, "XC"),
    (50, "L"),
    (40, "XL"),
    (10, "X"),
    (9, "IX"),
    (5, "V"),
    (4, "IV"),
    (1, "I"),
];

const SMALL: &[&str] = &[
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];

const TENS: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

static VOWELS: &[u8] = b"aeiouy";

/// How often each letter comes up in English text, in thousandths.
const FREQUENCIES: [u16; 26] = {
    let mut all = [0; 26];
    let known = *b"etaoinshrdlucmfwypvbgkjqxz";
    let mut at = 0;
    while at < known.len() {
        all[(known[at] - b'a') as usize] = 127 / (at as u16 / 2 + 1);
        at += 1;
    }
    all
};

fn to_roman(mut number: u16) -> String {
    let mut text = String::new();
    for &(value, letters) in &ROMAN {
        while number >= value {
            text += letters;
            number -= value;
        }
    }
    text
}

fn from_roman(text: &str) -> Option<u16> {
    let value = |letter| {
        Some(match letter {
            b'M' => 1000,
            b'D' => 500,
            b'C' => 100,
            b'L' => 50,
            b'X' => 10,
            b'V' => 5,
            b'I' => 1,
            _ => return None,
        })
    };
    let values = text.bytes().map(value).collect::<Option<Vec<u16>>>()?;
    let mut sum = 0;
    let mut rest = &values[..];
    while let [first, tail @ ..] = rest {
        rest = match tail {
            [second, tail @ ..] if first < second => {
                sum += second - first;
                tail
            }
            _ => {
                sum += first;
                tail
            }
        };
    }
    Some(sum)
}

fn in_words(number: u64) -> Cow<'static, str> {
    match number {
        0..=19 => SMALL[number as usize].into(),
        20..=99 => match (TENS[number as usize / 10 - 2], number % 10) {
            (ten, 0) => ten.into(),
            (ten, one) => format!("{ten}-{}", SMALL[one as usize]).into(),
        },
        100.. => {
            let (size, name) = match number {
                100..=999 => (100, "hundred"),
                1000..=999_999 => (1000, "thousand"),
                1_000_000..=999_999_999 => (1_000_000, "million"),
                _ => (1_000_000_000, "billion"),
            };
            let mut text = format!("{} {name}", in_words(number / size)).to_owned();
            if let rest @ 1.. = number % size {
                let joined = if rest < 100 { " and " } else { " " };
                text.push_str(joined);
                text.push_str(&in_words(rest));
            }
            Cow::Owned(text)
        }
    }
}

fn shifted(text: &str, by: u8) -> String {
    let shift = |letter: u8, first: u8| char::from((letter - first + by) % 26 + first);
    text.chars()
        .map(|c| match c {
            'a'..='z' => shift(c as u8, b'a'),
            'A'..='Z' => shift(c as u8, b'A'),
            _ => c,
        })
        .collect()
}

/// Finds out by how much a text was shifted, from how often its letters come up.
fn unshifted(text: &str) -> (u8, String) {
    let likely = |text: &str| -> u32 {
        let letters = text.bytes().filter(u8::is_ascii_alphabetic).map(|b| b.to_ascii_lowercase() - b'a');
        letters.map(|letter| u32::from(FREQUENCIES[usize::from(letter)])).sum()
    };
    let all = (0..26).map(|by| (by, shifted(text, by)));
    let (by, text) = all.max_by_key(|(_, text)| likely(text)).expect("there are twenty-six ways");
    ((26 - by) % 26, text)
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Code {
    Letter(char),
    Either(Box<(Code, Code)>),
}

impl Code {
    /// The shortest codes for a text, in which no code is the beginning of another.
    fn of(text: &str) -> Option<Code> {
        let mut counts = BTreeMap::new();
        for c in text.chars() {
            *counts.entry(c).or_insert(0usize) += 1;
        }
        let mut waiting: Vec<(usize, Code)> = counts.into_iter().map(|(c, count)| (count, Code::Letter(c))).collect();
        loop {
            waiting.sort_unstable_by(|one, other| other.cmp(one));
            match (waiting.pop(), waiting.pop()) {
                (Some((one, first)), Some((two, second))) => {
                    waiting.push((one + two, Code::Either(Box::new((first, second)))));
                }
                (last, _) => return last.map(|(_, code)| code),
            }
        }
    }

    fn table(&self, so_far: &mut String, table: &mut BTreeMap<char, String>) {
        match self {
            Code::Letter(c) => {
                table.insert(*c, so_far.clone());
            }
            Code::Either(both) => {
                for (bit, code) in [('0', &both.0), ('1', &both.1)] {
                    so_far.push(bit);
                    code.table(so_far, table);
                    so_far.pop();
                }
            }
        }
    }

    fn read<'b>(&self, mut bits: &'b [u8]) -> Option<(char, &'b [u8])> {
        let mut code = self;
        loop {
            match (code, bits) {
                (Code::Letter(c), _) => return Some((*c, bits)),
                (Code::Either(both), [b'0', rest @ ..]) => (code, bits) = (&both.0, rest),
                (Code::Either(both), [b'1', rest @ ..]) => (code, bits) = (&both.1, rest),
                _ => return None,
            }
        }
    }
}

fn broken(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("there is always a line");
        if !line.is_empty() && line.len() + 1 + word.len() > width {
            lines.push(word.to_string());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    lines
}

fn plural(word: &str) -> Cow<'_, str> {
    match word.as_bytes() {
        [.., b's' | b'x' | b'z'] | [.., b'c' | b's', b'h'] => Cow::Owned(format!("{word}es")),
        [start @ .., before, b'y'] if !VOWELS.contains(before) => {
            Cow::Owned(format!("{}{}ies", String::from_utf8_lossy(start), char::from(*before)))
        }
        [] => Cow::Borrowed(word),
        _ => Cow::Owned([word, "s"].concat()),
    }
}

fn hex(bytes: &[u8]) -> Result<String, std::fmt::Error> {
    let mut dump = String::new();
    for (row, line) in bytes.chunks(8).enumerate() {
        write!(dump, "{:04x} ", row * 8)?;
        for byte in line {
            write!(dump, " {byte:02x}")?;
        }
        let shown: String = line.iter().map(|b| if b.is_ascii_graphic() { *b as char } else { '.' }).collect();
        writeln!(dump, "{:pad$}{shown}", "", pad = (8 - line.len()) * 3 + 2)?;
    }
    Ok(dump)
}

pub fn main() {
    let years = [1066, 1789, 1994, 2026, 3999];
    let numerals = years.map(to_roman);
    assert!(numerals.iter().zip(years).all(|(text, year)| from_roman(text) == Some(year)));
    println!("{}", numerals.join(" "));
    for number in [7, 40, 99, 512, 1_000_021, 70_308_004_019] {
        println!("{number} is {}", in_words(number));
    }

    let saying = "Many hands make light work, and those who know each other well work best";
    let secret = shifted(saying, 11);
    let (by, plain) = unshifted(&secret);
    println!("{secret}\nwas shifted by {by}: {plain}");
    assert_eq!(plain, saying);

    let code = Code::of(saying).expect("the text has letters");
    let mut table = BTreeMap::new();
    code.table(&mut String::new(), &mut table);
    let bits: String = saying.chars().map(|c| table[&c].as_str()).collect();
    let read = std::iter::successors(code.read(bits.as_bytes()), |(_, rest)| code.read(rest)).map(|(c, _)| c);
    assert_eq!(read.take(saying.len()).collect::<String>(), saying);
    println!("{} bits in place of {}", bits.len(), saying.len() * 8);

    broken(saying, 24).iter().enumerate().for_each(|(at, line)| println!("{at}|{line:^24}|"));
    let words: HashSet<&str> = saying.split([' ', ',']).filter(|word| word.len() > 3).collect();
    let mut plurals: Vec<Cow<'_, str>> = ["box", "city", "day", "church"].iter().map(|word| plural(word)).collect();
    plurals.sort_by_key(|word| std::cmp::Reverse(word.len()));
    println!("{} long words, {plurals:?}", words.len());
    print!("{}", hex(&saying.as_bytes()[..20]).unwrap_or_default());
}
