//! Brackets that belong to comments, strings and characters, and tokens that look like others at
//! first: }} )) ]]
#![no_std]
#![no_main]
#![allow(unused_braces)]

mod shared;

use shared::{line, show};

/// How many token trees there are, whatever they are.
macro_rules! count {
    () => { 0 };
    ($one:tt $($more:tt)*) => { 1 + count!($($more)*) };
}

// A comment with brackets: }}} ))) ]]] {{{, "a quote and 'another one.
/* A longer one } with /* one more "in it, */ and with // the end of a line } */

/// A comment of the function, which is a token: } " '
fn strings() -> i64 {
    count! {
        "}" "\"}" "\\" "a \
        } b" b"}" b"\"}" r"\" r#""}"# r##"}"#}"## br"}\" br#"}"}"#
        "// no comment }" "/* none either }"
    }
}

fn characters() -> i64 {
    count! { '}' '{' '"' '\'' '\\' '\u{7d}' '\x7d' '/' 'a' '1' ' ' 'ü' '→' b'}' b'"' b'\'' b'\\' }
}

fn lifetimes() -> i64 {
    let names = count! { 'a 'b' 'static '_ '_' &'a u8 'a: 'b, "}" };
    names * 10 + count!('a "}" 'r "}" 'br "}")
}

fn numbers() -> i64 {
    let whole = count! {
        0 00 0_ 1_000 12_i64 0_u8 0b101 0b1_0u8 0o17 0x7fu8 0xe 0x_e 1u8 00b1 1..2 1..=2 1.max(2) 1.0.max(2.0)
    };
    let broken = count! { 1.5 1. 1.0e3 1e3 1E-3 1e+3 2.5f32 1f64 1_e3 1.e3 };
    whole * 100 + broken
}

fn marks() -> i64 {
    let joined = count! {
        :: -> => <- == != <= >= && || << >> <<= >>= .. ... ..= += -= *= /= %= ^= &= |=
    };
    let apart = count! { : : - > = > = = ! = < = > = & & | | . . + = / = };
    // Without a space between them, some of these belong together and some do not.
    let close = count! { <<=>>===!===&&&|||....+=-=->-=>=>::::;;,,@@~~??$ };
    joined * 10_000 + apart * 100 + close
}

fn names() -> i64 {
    count! { r r1 b br c cr rb r#fn r#match _ _a a_ über größe x·y Ünï_1 a.b.c a::b }
}

#[rustfmt::skip]
fn without_space()->i64{let a={1};let b={{2}};{{let _=(a);}}if a<b{a}else{b}}/* } */#[rustfmt::skip]fn close()->i64{3}

#[rustfmt::skip]
fn comments_in_between() -> i64 { // {
    let /* { */ mut sum /* } */ = 1; /* }} */ sum += 1; /**/ /***/ /*/ } */
    if sum == 2 /* } */ { /* { */ sum = 3 } // }
    sum /*
    } */ }

#[doc = "An attribute with brackets: }}"]
#[doc = r#"And another "one": }}"#]
fn negated(value: i64) -> i64 {
    -value
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(strings());
    show(characters());
    show(lifetimes());
    line();
    show(numbers());
    show(marks());
    show(names());
    line();
    show(without_space());
    show(close());
    show(comments_in_between());
    show(negated(4));
    line();
    0
}
