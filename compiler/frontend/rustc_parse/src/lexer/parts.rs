//! Splits a long file into tokens in parts, side by side.
//!
//! Only quotes and comments can hide a bracket, so one look at every byte finds all brackets of a
//! program. With them the file is cut into parts, each of which holds some whole token trees, and
//! the lexer goes through every part as if it were a file of its own. A cut has space on both of
//! its sides, so no token depends on what stands behind the next cut.
//!
//! Where the look at the bytes is not certain of something, and where there is anything to say
//! about a part, all this is forgotten and the lexer goes through the file from its start to its
//! end.

use std::mem;
use std::ops::Range;

use memchr::{memchr, memchr2};
use rustc_ast::token::Delimiter;
use rustc_ast::tokenstream::{DelimSpacing, DelimSpan, Spacing, TokenStream, TokenTree};
use rustc_data_structures::sync::{is_dyn_thread_safe, par_map};
use rustc_lexer::{Cursor, FrontmatterAllowed};
use rustc_session::parse::ParseSess;
use rustc_span::{BytePos, Pos, Span};

use super::Lexer;

/// A part has at least this many bytes. In builds that check everything they are few, so that
/// every test program has parts.
const STRETCH: usize = if cfg!(debug_assertions) { 64 } else { 16 << 10 };

/// The tokens of a file whose first byte has this position, if it is long enough to have parts and
/// there is nothing to say about it.
pub(super) fn lex_in_parts(
    psess: &ParseSess,
    source: &str,
    start: BytePos,
    frontmatter_allowed: &FrontmatterAllowed,
) -> Option<TokenStream> {
    let may_have_frontmatter = matches!(frontmatter_allowed, FrontmatterAllowed::Yes)
        && source.trim_start().starts_with("---");
    if source.len() < 2 * STRETCH || !is_dyn_thread_safe() || may_have_frontmatter {
        return None;
    }

    let pieces = cut(source)?;
    let mut parts = vec![];
    collect_parts(&pieces, &mut parts);
    let lexed: Option<Vec<(Vec<TokenTree>, ParseSess)>> = par_map(parts, |part: Range<usize>| {
        let notes = psess.part();
        let position = start + BytePos::from_usize(part.start);
        let trees = notes.dcx().in_silence(|| lex_part(&notes, &source[part], position))?;
        Some((trees, notes))
    });
    let (lexed, notes): (Vec<_>, Vec<_>) = lexed?.into_iter().unzip();
    let stream = put_together(pieces, &mut lexed.into_iter(), start);
    debug_assert_eq!(
        Some(&stream),
        lex_part(&psess.part(), source, start).map(TokenStream::new).as_ref(),
        "the parts of a file are not what the whole file is"
    );
    psess.add_parts(notes);
    Some(stream)
}

fn lex_part(notes: &ParseSess, source: &str, start: BytePos) -> Option<Vec<TokenTree>> {
    let cursor = Cursor::new(source, FrontmatterAllowed::No);
    let mut lexer = Lexer::new(notes, source, start, cursor, None);
    let (_, trees) = lexer.lex_token_trees(false).map_err(|error| error.cancel()).ok()?;
    lexer.diag_info.unmatched_delims.is_empty().then_some(trees)
}

/// What a file, or a long group between braces, consists of.
enum Piece {
    /// Whole token trees, which make up a part. They stand between these two places.
    Part(Range<usize>),
    /// A group with pieces of its own. Its braces are the first and the last byte.
    Group(Range<usize>, Vec<Piece>),
}

/// All parts, in the order of the source.
fn collect_parts(pieces: &[Piece], parts: &mut Vec<Range<usize>>) {
    for piece in pieces {
        match piece {
            Piece::Part(part) => parts.push(part.clone()),
            Piece::Group(_, inside) => collect_parts(inside, parts),
        }
    }
}

/// Puts the token trees of the parts, which come in the order of the source, where they belong.
fn put_together(
    pieces: Vec<Piece>,
    parts: &mut impl Iterator<Item = Vec<TokenTree>>,
    start: BytePos,
) -> TokenStream {
    let mut trees = vec![];
    for piece in pieces {
        match piece {
            Piece::Part(_) => trees.extend(parts.next().into_iter().flatten()),
            Piece::Group(range, inside) => {
                let brace = |at| {
                    let position = start + BytePos::from_usize(at);
                    Span::with_root_ctxt(position, position + BytePos(1))
                };
                let span = DelimSpan::from_pair(brace(range.start), brace(range.end - 1));
                let spacing = DelimSpacing::new(Spacing::Alone, Spacing::Alone);
                let inside = put_together(inside, parts, start);
                trees.push(TokenTree::Delimited(span, spacing, Delimiter::Brace, inside));
            }
        }
    }
    TokenStream::new(trees)
}

/// A group that is not at its end yet, or the whole file.
struct Level {
    /// The bracket that closes it.
    end: u8,
    /// Where it begins.
    open: usize,
    /// Where the piece begins that comes next.
    start: usize,
    /// How many pieces there were when it began. Those behind them are its own.
    first: usize,
    /// Whether it may have pieces of its own.
    can_be_cut: bool,
}

/// Cuts a source into pieces, if it can be done at all.
fn cut(source: &str) -> Option<Vec<Piece>> {
    let bytes = source.as_bytes();
    // The start and the end of the source are as good as space.
    let is_space = |at: usize| bytes.get(at).is_none_or(u8::is_ascii_whitespace);
    let has_space_around = |at: usize| is_space(at.wrapping_sub(1)) && is_space(at + 1);

    let mut pieces = vec![];
    let mut around = vec![];
    let mut level = Level { end: 0, open: 0, start: 0, first: 0, can_be_cut: true };
    let mut at = 0;
    while let Some(len) = bytes[at..].iter().position(|&byte| SIGNS[usize::from(byte)]) {
        at += len;
        at = match bytes[at] {
            b'/' => end_of_comment(bytes, at)?,
            b'"' => end_of_string(bytes, at)?,
            b'\'' => end_of_character(source, at)?,
            open @ (b'(' | b'[' | b'{') => {
                let end = match open {
                    b'(' => b')',
                    b'[' => b']',
                    _ => b'}',
                };
                let can_be_cut = level.can_be_cut && open == b'{' && has_space_around(at);
                let inner = Level { end, open: at, start: at + 1, first: pieces.len(), can_be_cut };
                around.push(mem::replace(&mut level, inner));
                at + 1
            }
            close => {
                let inner = mem::replace(&mut level, around.pop()?);
                if inner.end != close {
                    return None;
                }
                let end = at + 1;
                if inner.can_be_cut && inner.first < pieces.len() && has_space_around(at) {
                    pieces.push(Piece::Part(inner.start..at));
                    let inside = pieces.split_off(inner.first);
                    pieces.push(Piece::Part(level.start..inner.open));
                    pieces.push(Piece::Group(inner.open..end, inside));
                    level.start = end;
                } else {
                    pieces.truncate(inner.first);
                    if level.can_be_cut && end - level.start >= STRETCH && is_space(end) {
                        pieces.push(Piece::Part(level.start..end));
                        level.start = end;
                    }
                }
                end
            }
        };
    }
    if !around.is_empty() || pieces.is_empty() {
        return None;
    }
    pieces.push(Piece::Part(level.start..bytes.len()));
    Some(pieces)
}

/// The bytes that brackets, quotes and comments begin with.
static SIGNS: [bool; 256] = {
    let mut signs = [false; 256];
    let mut rest: &[u8] = b"()[]{}\"'/";
    while let [sign, others @ ..] = rest {
        signs[*sign as usize] = true;
        rest = others;
    }
    signs
};

/// The place behind the comment that begins here. A slash by itself is passed by.
fn end_of_comment(bytes: &[u8], start: usize) -> Option<usize> {
    let mut at = start + 2;
    match bytes.get(start + 1) {
        Some(b'/') => Some(memchr(b'\n', &bytes[at..]).map_or(bytes.len(), |len| at + len)),
        Some(b'*') => {
            let mut depth = 1;
            while depth > 0 {
                at += memchr2(b'/', b'*', &bytes[at..])?;
                at += match (bytes[at], bytes.get(at + 1)) {
                    (b'/', Some(b'*')) => {
                        depth += 1;
                        2
                    }
                    (b'*', Some(b'/')) => {
                        depth -= 1;
                        2
                    }
                    _ => 1,
                };
            }
            Some(at)
        }
        _ => Some(start + 1),
    }
}

/// The place behind the string whose first quote stands here, if it begins in a usual way.
fn end_of_string(bytes: &[u8], quote: usize) -> Option<usize> {
    let hashes = bytes[..quote].iter().rev().take_while(|&&byte| byte == b'#').count();
    let end = quote - hashes;
    let start = end - bytes[..end].iter().rev().take_while(|byte| is_part_of_name(byte)).count();
    // A lifetime may look like the first letter of a string.
    if start > 0 && bytes[start - 1] == b'\'' {
        return None;
    }
    let mut at = quote + 1;
    match &bytes[start..end] {
        b"r" | b"br" => loop {
            at += memchr(b'"', &bytes[at..])? + 1;
            let end = at + hashes;
            if bytes.get(at..end)?.iter().all(|&byte| byte == b'#') {
                return Some(end);
            }
        },
        b"" | b"b" if hashes == 0 => loop {
            at += memchr2(b'"', b'\\', bytes.get(at..)?)?;
            if bytes[at] == b'"' {
                return Some(at + 1);
            }
            at += 2;
        },
        _ => None,
    }
}

/// The place behind the character or the lifetime that begins with the quote here.
fn end_of_character(source: &str, quote: usize) -> Option<usize> {
    /// Nothing between two quotes has more bytes behind a backslash.
    const LONGEST_ESCAPE: usize = 32;
    let bytes = source.as_bytes();
    let first = source[quote + 1..].chars().next()?;
    let behind = quote + 1 + first.len_utf8();
    match first {
        '\\' => {
            // What stands behind the backslash may be a quote itself.
            let start = behind + 1;
            let len = bytes.get(start..)?.iter().take(LONGEST_ESCAPE).position(|&b| b == b'\'')?;
            Some(start + len + 1)
        }
        '\'' => None,
        _ if bytes.get(behind) == Some(&b'\'') => Some(behind + 1),
        'a'..='z' | 'A'..='Z' | '_' => {
            let len = bytes[behind..].iter().take_while(|byte| is_part_of_name(byte)).count();
            let end = behind + len;
            (!matches!(bytes.get(end), Some(b'\'' | b'#'))).then_some(end)
        }
        _ => None,
    }
}

/// Whether a name may have this byte. In other alphabets, letters consist of such as are not ASCII.
fn is_part_of_name(byte: &u8) -> bool {
    byte.is_ascii_alphanumeric() || *byte == b'_' || !byte.is_ascii()
}
