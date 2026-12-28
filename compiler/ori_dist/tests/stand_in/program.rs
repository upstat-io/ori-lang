//! Stands in for a compiler: it reads a crate and writes how often each letter is in it. A word in the crate can make it
//! go wrong. Without a crate it says how it was built and where some of its functions lie.

use std::os::unix::process::CommandExt;
use std::process::{Command, exit, id};

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [.., to, from] = arguments.as_slice() else {
        println!("{}", env!("FLAGS"));
        for place in [read_crate as *const (), count_letters as *const (), break_down as *const ()] {
            println!("{}", place.addr());
        }
        return;
    };
    let text = read_crate(from);
    let letters = count_letters(&text);
    let says = |word: &str| text.contains(word);
    refuse(says("refused"), from);
    if says("confused") {
        eprintln!("error: ori does not support this option yet\n\nerror: aborting due to 1 previous error");
        exit(1);
    }
    if says("broken") {
        break_down();
    }
    let changes = if says("changing") { id() } else { 0 };
    std::fs::write(to, format!("{letters:?} {changes}")).unwrap();
    if says("silent") {
        // Another program takes its place, so it does not come to write down what it has counted.
        panic!("{}", Command::new("true").exec());
    }
}

/// No training that is good for anything comes here.
#[unsafe(no_mangle)]
#[inline(never)]
fn break_down() {
    panic!("this must never happen");
}

/// Here it is most of the time, but never at the warning.
#[unsafe(no_mangle)]
#[inline(never)]
fn count_letters(text: &str) -> [u32; 26] {
    let mut letters = [0; 26];
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' => letters[usize::from(byte - b'a')] += 1,
            0 => eprintln!("warning: there is a zero in the crate"),
            _ => {}
        }
    }
    letters
}

/// Here it is only once, but before all others.
#[unsafe(no_mangle)]
#[inline(never)]
fn read_crate(from: &str) -> String {
    std::fs::read_to_string(from).unwrap()
}

/// Here it is only once as well. A training may need both ways.
#[unsafe(no_mangle)]
#[inline(never)]
fn refuse(is_wrong: bool, from: &str) {
    if is_wrong {
        eprintln!("error: ori does not support this word yet\n --> {from}:1:1");
        exit(1);
    }
}
