//! Parses a file without stopping at every function for its body.
//!
//! A body is a group of tokens between two braces, so to pass over one is a single step. The parser
//! that goes through the file leaves the bodies of functions out. After that they are parsed in
//! parts, side by side, and put where they belong. The nodes in them get their numbers at once, so
//! nobody has to walk through a body for that, unless there is a macro to expand in it.
//!
//! If there is anything to say about the file, this way ends without a result and leaves no trace,
//! and the file is parsed once more from its start to its end. So messages, and what the parser
//! makes of a mistake, do not depend on any of this.

use std::cell::RefCell;
use std::iter::{self, Peekable};

use rustc_ast::contents::Contents;
use rustc_ast::node_id::NodeNumbers;
use rustc_ast::token;
use rustc_ast::tokenstream::{TokenStream, TokenTree};
use rustc_ast::{
    AssocItem, AssocItemKind, AttrStyle, AttrVec, Block, BlockCheckMode, Fn, ForeignItemKind, Item,
    ItemKind, ModKind, ModSpans, NodeId,
};
use rustc_data_structures::sync::par_map;
use rustc_errors::PResult;
use rustc_session::parse::ParseSess;
use rustc_span::{BytePos, Span};
use thin_vec::ThinVec;

use super::Parser;
use crate::exp;

/// The bodies that begin in one stretch of a file, which has this many bytes, make up a part.
const STRETCH: u32 = 16 << 10;

/// What a file holds as a module: its attributes and its items.
type Module = (AttrVec, ThinVec<Box<Item>>, ModSpans);

impl<'a> Parser<'a> {
    /// Parses a file, whose first token is the current one, as the contents of a module.
    pub fn parse_file(mut self) -> PResult<'a, Module> {
        match self.parse_file_in_parts() {
            Some(module) => Ok(module),
            None => self.parse_mod(exp!(Eof)),
        }
    }

    fn parse_file_in_parts(&self) -> Option<Module> {
        let psess = self.psess;
        let around = psess.part();
        let left_bodies = RefCell::new(vec![]);
        let (attrs, mut items, spans) = around.dcx().in_silence(|| {
            let mut parser: Parser<'_> = self.clone();
            parser.psess = &around;
            parser.left_bodies = Some(&left_bodies);
            parser.parse_mod(exp!(Eof)).map_err(|error| error.cancel()).ok()
        })?;

        let bodies = left_bodies.into_inner();
        let numbers = Numbers::take_for(&bodies, psess)?;
        let stretch = |body: &TokenTree| body.span().lo().0 / STRETCH;
        let parts = bodies.chunk_by(|one, next| stretch(one) == stretch(next)).collect::<Vec<_>>();
        let parts: Option<Vec<(Vec<Box<Block>>, ParseSess)>> = par_map(parts, |bodies| {
            let notes = psess.part();
            let parse = || bodies.iter().map(|body| parse_body(&notes, body, numbers)).collect();
            Some((notes.dcx().in_silence(parse)?, notes))
        });

        let (parsed, notes): (Vec<_>, Vec<_>) = parts?.into_iter().unzip();
        let mut parsed = parsed.into_iter().flatten().peekable();
        fill(&mut items, &mut parsed);
        if parsed.next().is_some() {
            return None;
        }
        psess.add_parts(iter::once(around).chain(notes));
        Some((attrs, items, spans))
    }

    /// Leaves out the body of a function that begins with the current token, if this parser does
    /// so. Until it is parsed, an empty block that has its span stands for it.
    pub(super) fn leave_body(&mut self) -> Option<Box<Block>> {
        let left_bodies = self.left_bodies.filter(|_| self.token == token::OpenBrace)?;
        // Attributes at the start of a body belong to the function.
        let begins_with_attribute = self.look_ahead(1, |token| match token.kind {
            token::Pound => self.look_ahead(2, |next| *next == token::Bang),
            token::DocComment(_, style, _) => style == AttrStyle::Inner,
            _ => false,
        });
        if begins_with_attribute {
            return None;
        }
        let body = self.token_cursor.clone_enclosing_delim();
        let span = body.span();
        left_bodies.borrow_mut().push(body);
        self.token_cursor.bump_to_end();
        self.bump(); // The opening brace, and with it all that stands between the two.
        self.bump(); // The closing brace.
        Some(self.mk_block(ThinVec::new(), BlockCheckMode::Default, Contents::all(), span))
    }
}

/// Parses the body of a function. If there is nothing to expand in it, its nodes keep the numbers
/// that they get here.
fn parse_body(notes: &ParseSess, body: &TokenTree, all: Numbers) -> Option<Box<Block>> {
    let numbers = all.of(body.span());
    let tokens = TokenStream::new(vec![body.clone()]);
    let mut parser = Parser::new(notes, tokens, None).numbered(&numbers);
    parser.in_fn_body = true;
    let parsed = parser.parse_block_common(parser.token.span, BlockCheckMode::Default, None);
    let (_, mut block) = parsed.map_err(|error| error.cancel()).ok()?;
    block.contents = parser.settle(block.contents);
    Some(block)
}

/// The numbers for the nodes in the bodies of a file. Each byte of the source has two of its own,
/// which is enough, since most nodes take more than a byte to write down. So bodies never share a
/// number, in whatever order they are parsed. A file that is parsed twice takes others each time.
#[derive(Clone, Copy)]
struct Numbers {
    /// Where the first body begins.
    start: BytePos,
    /// The first of the two numbers for the byte there.
    first: NodeId,
}

impl Numbers {
    /// Takes the numbers for these bodies, which stand in the order of the file, if there are still
    /// enough.
    fn take_for(bodies: &[TokenTree], psess: &ParseSess) -> Option<Self> {
        let start = bodies.first().map_or(BytePos(0), |body| body.span().lo());
        let end = bodies.last().map_or(start, |body| body.span().hi());
        let first = psess.body_numbers.take((end - start).0.checked_mul(2)?)?;
        Some(Numbers { start, first })
    }

    /// Those for the body that stands here.
    fn of(self, body: Span) -> NodeNumbers {
        let before = 2 * (body.lo() - self.start).0;
        NodeNumbers::new(self.first + before as usize, 2 * (body.hi() - body.lo()).0)
    }
}

/// Puts the bodies into the functions that they were left out of, which come in the same order.
fn fill(items: &mut [Box<Item>], bodies: &mut Peekable<impl Iterator<Item = Box<Block>>>) {
    for item in items {
        match &mut item.kind {
            ItemKind::Fn(function) => put(function, bodies),
            ItemKind::Trait(item) => fill_associated(&mut item.items, bodies),
            ItemKind::Impl(item) => fill_associated(&mut item.items, bodies),
            ItemKind::ForeignMod(module) => {
                for item in &mut module.items {
                    if let ForeignItemKind::Fn(function) = &mut item.kind {
                        put(function, bodies);
                    }
                }
            }
            ItemKind::Mod(_, _, ModKind::Loaded(items, ..)) => fill(items, bodies),
            _ => {}
        }
    }
}

fn fill_associated(
    items: &mut [Box<AssocItem>],
    bodies: &mut Peekable<impl Iterator<Item = Box<Block>>>,
) {
    for item in items {
        if let AssocItemKind::Fn(function) = &mut item.kind {
            put(function, bodies);
        }
    }
}

fn put(function: &mut Fn, bodies: &mut Peekable<impl Iterator<Item = Box<Block>>>) {
    if let Some(left_out) = &mut function.body
        && let Some(body) = bodies.next_if(|body| body.span == left_out.span)
    {
        *left_out = body;
    }
}
