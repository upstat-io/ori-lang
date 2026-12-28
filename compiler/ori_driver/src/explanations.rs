//! Shows what the documentation of Rust says about an error, for `--explain`.
//!
//! On a terminal, it comes in colours and in the program that the user has chosen for reading.

use std::env;
use std::io::{self, IsTerminal, Write};
use std::process::{Command, Stdio};

use anstyle::{AnsiColor, Style};
use rustc_errors::markdown::MdStream;
use rustc_errors::{ColorConfig, ErrCode};
use rustc_lexer::{FrontmatterAllowed, LiteralKind, TokenKind, tokenize};

/// The explanation of an error, given as `E0308`, `e0308` or `308`. It is written in Markdown.
pub fn explanation(code: &str) -> Option<String> {
    let upper = code.to_ascii_uppercase();
    let number =
        upper.strip_prefix('E').unwrap_or(&upper).parse().ok().filter(|number| *number <= ErrCode::MAX_AS_U32)?;
    let description = rustc_errors::codes::try_find_description(ErrCode::from_u32(number)).ok()?;
    let (mut text, mut is_code) = (String::new(), false);
    for line in description.lines() {
        let inner = line.trim_start();
        if inner.starts_with("```") {
            is_code = !is_code;
            // What follows on the line is for the tests of the documentation.
            text += &line[..line.len() - inner.len() + 3];
        } else if is_code && inner.starts_with("# ") {
            continue;
        } else {
            text += line;
        }
        text.push('\n');
    }
    Some(text)
}

/// Shows an explanation to whoever has asked for it.
pub fn show(text: &str, color: ColorConfig) {
    let is_on_terminal = io::stdout().is_terminal();
    if is_on_terminal && show_in_pager(text, color) {
        return;
    }
    match color {
        ColorConfig::Always => crate::show(&colored(text)),
        ColorConfig::Auto if is_on_terminal => crate::show(&colored(text)),
        _ => crate::show(text),
    }
}

/// Programs for reading that are known to show colours.
const WITH_COLORS: [&str; 4] = ["less", "bat", "batcat", "delta"];

/// Shows a text in the user's program for reading, and tells whether there is one.
fn show_in_pager(text: &str, color: ColorConfig) -> bool {
    let pager = env::var_os("PAGER").unwrap_or_else(|| "less".into());
    let is_colored = match color {
        ColorConfig::Always => true,
        ColorConfig::Auto => WITH_COLORS.iter().any(|known| pager == *known),
        ColorConfig::Never => false,
    };
    let mut command = Command::new(&pager);
    if pager == "less" {
        // Without this it shows how a colour is written instead of the colour.
        command.arg("-R");
    }
    let Ok(mut running) = command.stdin(Stdio::piped()).spawn() else { return false };
    let mut input = running.stdin.take().expect("it was asked for");
    let is_written = input.write_all(if is_colored { colored(text) } else { text.into() }.as_bytes()).is_ok();
    drop(input);
    running.wait().is_ok() && is_written
}

/// A text in Markdown, as a terminal shows it.
fn colored(text: &str) -> String {
    let mut buffer = vec![];
    MdStream::parse_str(text).write_anstream_buf(&mut buffer, Some(&highlight)).expect("memory takes everything");
    String::from_utf8(buffer).expect("nothing but text has been written")
}

const PRIMITIVE_TYPES: &str = "i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64 char bool";

const KEYWORDS: &str = "
    as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut
    pub ref static struct super trait true type unsafe use where while
";

/// Colours the words of Rust code by what they are.
fn highlight(code: &str, buffer: &mut Vec<u8>) -> io::Result<()> {
    let mut rest = code;
    let mut is_after_fn = false;
    for token in tokenize(code, FrontmatterAllowed::No) {
        let (text, after) = rest.split_at(token.len as usize);
        rest = after;
        let is_among = |words: &str| words.split_whitespace().any(|word| word == text);
        let color = match token.kind {
            _ if is_after_fn => Some(AnsiColor::Blue),
            TokenKind::Ident if is_among(PRIMITIVE_TYPES) => Some(AnsiColor::Cyan),
            TokenKind::Ident if text.starts_with(char::is_uppercase) => Some(AnsiColor::Yellow),
            TokenKind::Ident if text == "derive" => Some(AnsiColor::BrightRed),
            // Something is called here.
            TokenKind::Ident if rest.starts_with('(') => Some(AnsiColor::Blue),
            TokenKind::Ident if is_among(KEYWORDS) => Some(AnsiColor::BrightMagenta),
            TokenKind::Ident => None,
            TokenKind::Literal {
                kind:
                    LiteralKind::Str { .. }
                    | LiteralKind::Char { .. }
                    | LiteralKind::RawStr { .. }
                    | LiteralKind::CStr { .. },
                ..
            } => Some(AnsiColor::Green),
            TokenKind::Literal { .. } => Some(AnsiColor::BrightRed),
            _ => Some(AnsiColor::BrightWhite),
        };
        let mut style = Style::new().fg_color(color.map(Into::into));
        if color == Some(AnsiColor::BrightWhite) {
            style = style.dimmed();
        }
        is_after_fn = if is_after_fn { text == " " } else { token.kind == TokenKind::Ident && text == "fn" };
        write!(buffer, "{style}{text}{style:#}")?;
    }
    Ok(())
}
