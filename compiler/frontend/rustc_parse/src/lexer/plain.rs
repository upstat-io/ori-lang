//! The plain tokens: names, whole numbers, marks and single characters, all of them ASCII.
//!
//! Nearly everything in a program is one of these, and a look at a few bytes tells which. Whatever
//! needs more than that is left to the long way, which knows all of the language: comments,
//! strings, lifetimes, other numbers and characters, other alphabets, and everything that is wrong.

use std::mem;

use rustc_ast::token::{self, IdentIsRaw, Lit, Token, TokenKind};
use rustc_span::{BytePos, Pos, Symbol, kw};

use super::Lexer;

/// What a byte is good for.
#[derive(Clone, Copy)]
enum Class {
    Space,
    Letter,
    Digit,
    /// Part of names, where it counts as a letter, and of numbers.
    Underscore,
    /// A token by itself.
    Mark(TokenKind),
    /// The beginning of a character or of a lifetime.
    Quote,
    /// Only the long way can tell.
    Other,
}

static CLASSES: [Class; 256] = {
    let mut classes = [Class::Other; 256];
    let mut byte = 0;
    while byte < classes.len() {
        classes[byte] = match byte as u8 {
            b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r' => Class::Space,
            b'a'..=b'z' | b'A'..=b'Z' => Class::Letter,
            b'0'..=b'9' => Class::Digit,
            b'_' => Class::Underscore,
            b'\'' => Class::Quote,
            b';' => Class::Mark(token::Semi),
            b',' => Class::Mark(token::Comma),
            b'.' => Class::Mark(token::Dot),
            b'(' => Class::Mark(token::OpenParen),
            b')' => Class::Mark(token::CloseParen),
            b'{' => Class::Mark(token::OpenBrace),
            b'}' => Class::Mark(token::CloseBrace),
            b'[' => Class::Mark(token::OpenBracket),
            b']' => Class::Mark(token::CloseBracket),
            b'@' => Class::Mark(token::At),
            b'#' => Class::Mark(token::Pound),
            b'~' => Class::Mark(token::Tilde),
            b'?' => Class::Mark(token::Question),
            b':' => Class::Mark(token::Colon),
            b'$' => Class::Mark(token::Dollar),
            b'=' => Class::Mark(token::Eq),
            b'!' => Class::Mark(token::Bang),
            b'<' => Class::Mark(token::Lt),
            b'>' => Class::Mark(token::Gt),
            b'-' => Class::Mark(token::Minus),
            b'&' => Class::Mark(token::And),
            b'|' => Class::Mark(token::Or),
            b'+' => Class::Mark(token::Plus),
            b'*' => Class::Mark(token::Star),
            b'/' => Class::Mark(token::Slash),
            b'^' => Class::Mark(token::Caret),
            b'%' => Class::Mark(token::Percent),
            _ => Class::Other,
        };
        byte += 1;
    }
    classes
};

/// A piece of the source, from some place on.
#[derive(Clone, Copy)]
struct Rest<'a>(&'a str);

impl<'a> Rest<'a> {
    #[inline]
    fn byte(self, at: usize) -> Option<u8> {
        self.0.as_bytes().get(at).copied()
    }

    /// What the byte there is good for. At the end there is nothing to be had.
    #[inline]
    fn class(self, at: usize) -> Class {
        self.byte(at).map_or(Class::Other, |byte| CLASSES[usize::from(byte)])
    }

    /// The first place from here on whose byte does not belong to it any more.
    #[inline]
    fn end(self, mut at: usize, belongs: impl Fn(Class) -> bool) -> usize {
        while belongs(self.class(at)) {
            at += 1;
        }
        at
    }

    /// The end of the name whose first letter is in front of this place, unless it goes on in
    /// another alphabet.
    #[inline]
    fn end_of_name(self, at: usize) -> Option<usize> {
        let end =
            self.end(at, |class| matches!(class, Class::Letter | Class::Digit | Class::Underscore));
        self.byte(end).is_none_or(|byte| byte.is_ascii()).then_some(end)
    }

    fn from(self, at: usize) -> Rest<'a> {
        Rest(&self.0[at..])
    }

    fn intern(self, len: usize) -> Symbol {
        Symbol::intern(&self.0[..len])
    }

    /// The first bytes as one number, if they are few enough.
    #[inline]
    fn as_number(self, len: usize) -> Option<u128> {
        const MOST: usize = size_of::<u128>();
        if len > MOST {
            return None;
        }
        let bytes = self.0.as_bytes();
        let number = match bytes.first_chunk() {
            Some(first) => u128::from_le_bytes(*first),
            None => {
                let mut first = [0; MOST];
                first[..len].copy_from_slice(&bytes[..len]);
                u128::from_le_bytes(first)
            }
        };
        Some(number & (u128::MAX >> (8 * (MOST - len))))
    }
}

/// Names and other short texts that came up before, each with its symbol. A program says the same
/// few of them again and again, so most need not be looked up in the table that all threads share.
pub(super) struct Known {
    places: Vec<Place>,
}

/// Room for one text, until another one comes that belongs here as well.
#[derive(Clone, Copy)]
struct Place {
    /// The bytes of the text. None of them is zero, so they also say how many there are.
    text: u128,
    symbol: Symbol,
    /// Whether it was the name of something, and not only a number or a character.
    is_name: bool,
}

impl Known {
    /// Has more places for a long source than for a short one.
    pub(super) fn new(source: &str) -> Known {
        let count = (source.len() / 8).next_power_of_two().clamp(16, 1024);
        Known { places: vec![Place { text: 0, symbol: kw::Underscore, is_name: false }; count] }
    }

    /// The symbol for the first bytes of a text.
    #[inline]
    fn symbol(&mut self, text: Rest<'_>, len: usize) -> Symbol {
        self.place(text, len).map_or_else(|| text.intern(len), |place| place.symbol)
    }

    /// The symbol for a name, and whether this may be the first time that it comes up.
    #[inline]
    fn name(&mut self, text: Rest<'_>, len: usize) -> (Symbol, bool) {
        match self.place(text, len) {
            Some(place) => (place.symbol, !mem::replace(&mut place.is_name, true)),
            None => (text.intern(len), true),
        }
    }

    /// The place that holds the first bytes of a text, if they are few enough.
    #[inline]
    fn place(&mut self, text: Rest<'_>, len: usize) -> Option<&mut Place> {
        let number = text.as_number(len)?;
        let mixed = (number as u64 ^ (number >> 64) as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let at = (mixed >> 32) as usize & (self.places.len() - 1);
        let place = &mut self.places[at];
        if place.text != number {
            *place = Place { text: number, symbol: text.intern(len), is_name: false };
        }
        Some(place)
    }
}

impl Lexer<'_, '_> {
    /// Passes by plain space, and says whether there was any.
    #[inline]
    pub(super) fn skip_space(&mut self) -> bool {
        let count = Rest(self.cursor.as_str()).end(0, |class| matches!(class, Class::Space));
        self.skip(count);
        count > 0
    }

    /// The next token, if it is a plain one. Otherwise nothing has been passed by.
    #[inline]
    pub(super) fn plain_token(&mut self) -> Option<Token> {
        let rest = Rest(self.cursor.as_str());
        let start = self.pos;
        let (kind, len) = match rest.class(0) {
            Class::Letter | Class::Underscore => {
                let len = rest.end_of_name(1)?;
                // This may be the beginning of a literal.
                if let Some(b'"' | b'\'' | b'#') = rest.byte(len) {
                    return None;
                }
                let (name, may_be_new) = self.known.name(rest, len);
                if may_be_new {
                    let span = self.mk_sp(start, start + BytePos::from_usize(len));
                    self.psess.symbol_gallery.insert(name, span);
                }
                (token::Ident(name, IdentIsRaw::No), len)
            }
            Class::Digit => {
                let digits = rest.end(1, |class| matches!(class, Class::Digit | Class::Underscore));
                let is_whole = match rest.byte(digits) {
                    // `1..2` and `1.max(2)`, but not `1.5` and `1.`.
                    Some(b'.') => matches!(
                        rest.class(digits + 1),
                        Class::Mark(token::Dot) | Class::Letter | Class::Underscore
                    ),
                    Some(b'e' | b'E') => false,
                    Some(b'b' | b'o' | b'x') => rest.0[..digits] != *"0",
                    _ => true,
                };
                if !is_whole {
                    return None;
                }
                let len = rest.end_of_name(digits)?;
                let symbol = self.known.symbol(rest, digits);
                let suffix =
                    (len > digits).then(|| self.known.symbol(rest.from(digits), len - digits));
                (token::Literal(Lit { kind: token::Integer, symbol, suffix }), len)
            }
            Class::Mark(kind) => {
                match (kind, rest.byte(1)) {
                    // The beginning of a comment, or of a string of a later edition.
                    (token::Slash, Some(b'/' | b'*')) | (token::Pound, Some(b'"' | b'#')) => {
                        return None;
                    }
                    (
                        token::Semi | token::CloseParen | token::CloseBrace | token::CloseBracket,
                        _,
                    ) => self.last_lifetime = None,
                    _ => {}
                }
                (kind, 1)
            }
            Class::Quote => {
                // One character between two quotes, with nothing behind it that belongs to it.
                let is_plain = matches!(rest.byte(1), Some(b' '..=b'~'))
                    && !matches!(rest.byte(1), Some(b'\'' | b'\\'))
                    && rest.byte(2) == Some(b'\'')
                    && rest.end_of_name(3) == Some(3);
                if !is_plain {
                    return None;
                }
                let symbol = self.known.symbol(rest.from(1), 1);
                (token::Literal(Lit { kind: token::Char, symbol, suffix: None }), 3)
            }
            Class::Space | Class::Other => return None,
        };
        self.skip(len);
        Some(Token::new(kind, self.mk_sp(start, self.pos)))
    }

    #[inline]
    fn skip(&mut self, count: usize) {
        self.cursor.skip(count);
        self.pos = self.pos + BytePos::from_usize(count);
    }
}
