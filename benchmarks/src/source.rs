//! Rust source text: where its functions lie, which numbers they hold, and how to make another program of it.

use std::ops::Range;

use anyhow::{Context, Result};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};

/// A part of a text, and what takes its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub at: Range<usize>,
    pub with: String,
}

/// Makes all changes at once. They must not overlap.
pub(crate) fn apply(text: &str, mut edits: Vec<Edit>) -> String {
    edits.sort_by_key(|edit| (edit.at.start, edit.at.end));
    let mut changed = String::with_capacity(text.len());
    let mut done = 0;
    for Edit { at, with } in edits {
        changed.push_str(&text[done..at.start]);
        changed.push_str(&with);
        done = at.end;
    }
    changed + &text[done..]
}

/// A source file, taken apart.
pub(crate) struct Parsed {
    pub file: syn::File,
    /// What stands in front of the part that was parsed.
    before: usize,
}

impl Parsed {
    /// Takes the text of a file apart.
    pub fn new(text: &str) -> Result<Parsed> {
        let file = syn::parse_file(text).context("this is no Rust source")?;
        let mark = text.len() - text.trim_start_matches('\u{feff}').len();
        let before = mark + file.shebang.as_ref().map_or(0, String::len);
        Ok(Parsed { file, before })
    }

    /// Where something of the file lies in the text.
    pub fn place(&self, part: &impl Spanned) -> Range<usize> {
        let at = part.span().byte_range();
        at.start + self.before..at.end + self.before
    }

    /// All functions with a body, in the order in which they begin.
    pub fn functions(&self) -> Vec<Function> {
        let mut search = Search { parsed: self, found: vec![], open: vec![] };
        search.visit_file(&self.file);
        search.found
    }
}

/// A function with a body.
#[derive(Debug)]
pub(crate) struct Function {
    /// Where its first statement begins, or would begin.
    pub begin: usize,
    pub is_const: bool,
    /// Those in its expressions. The ones that a type or a pattern depends on are left out, and so are those that
    /// belong to another function within it.
    pub numbers: Vec<Number>,
}

/// A whole number as it is written.
#[derive(Clone, Debug)]
pub(crate) struct Number {
    pub at: Range<usize>,
    pub value: u128,
    /// Its type, if it names one.
    pub suffix: String,
}

impl Number {
    /// Puts another one in its place.
    pub fn becomes(&self, value: u128) -> Edit {
        Edit { at: self.at.clone(), with: format!("{value}{}", self.suffix) }
    }
}

struct Search<'a> {
    parsed: &'a Parsed,
    found: Vec<Function>,
    /// The functions around the place where the search is, by their position in `found`.
    open: Vec<usize>,
}

impl Search<'_> {
    fn function(&mut self, signature: &syn::Signature, body: &syn::Block) {
        let begin = self.parsed.place(&body.brace_token.span.open()).end;
        self.open.push(self.found.len());
        self.found.push(Function { begin, is_const: signature.constness.is_some(), numbers: vec![] });
        self.visit_block(body);
        self.open.pop();
    }
}

impl<'ast> Visit<'ast> for Search<'_> {
    fn visit_item_fn(&mut self, function: &'ast syn::ItemFn) {
        self.function(&function.sig, &function.block);
    }

    fn visit_impl_item_fn(&mut self, function: &'ast syn::ImplItemFn) {
        self.function(&function.sig, &function.block);
    }

    fn visit_trait_item_fn(&mut self, function: &'ast syn::TraitItemFn) {
        if let Some(body) = &function.default {
            self.function(&function.sig, body);
        }
    }

    fn visit_expr_lit(&mut self, literal: &'ast syn::ExprLit) {
        let syn::Lit::Int(number) = &literal.lit else {
            return;
        };
        let (Some(function), Ok(value)) = (self.open.last(), number.base10_parse()) else {
            return;
        };
        let at = self.parsed.place(number);
        self.found[*function].numbers.push(Number { at, value, suffix: number.suffix().to_string() });
    }

    fn visit_expr_repeat(&mut self, repeat: &'ast syn::ExprRepeat) {
        // How often it is repeated is a part of its type.
        visit::visit_expr(self, &repeat.expr);
    }

    fn visit_attribute(&mut self, _: &'ast syn::Attribute) {}
    fn visit_item_const(&mut self, _: &'ast syn::ItemConst) {}
    fn visit_item_static(&mut self, _: &'ast syn::ItemStatic) {}
    fn visit_pat(&mut self, _: &'ast syn::Pat) {}
    fn visit_path_arguments(&mut self, _: &'ast syn::PathArguments) {}
    fn visit_type(&mut self, _: &'ast syn::Type) {}
}

/// Changes to a single function each, the ones nearest to the middle of the text first. Any of them may turn out to be
/// one that a compiler refuses.
pub(crate) fn changes(text: &str) -> Result<Vec<Edit>> {
    let mut functions = Parsed::new(text)?.functions();
    functions.sort_by_key(|function| function.begin.abs_diff(text.len() / 2));
    let other = |number: &Number| number.becomes(if number.value < 100 { number.value + 1 } else { number.value - 1 });
    let numbers = functions.iter().filter_map(|function| function.numbers.first().map(other));
    // A function without a number gets a statement that no compiler leaves out.
    let statement = |begin: usize| Edit { at: begin..begin, with: " ::std::hint::black_box(1_u32);".to_string() };
    let statements = functions.iter().filter(|function| !function.is_const).map(|function| statement(function.begin));
    Ok(numbers.chain(statements).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbers(text: &str) -> Vec<Vec<u128>> {
        let functions = Parsed::new(text).unwrap().functions();
        functions.iter().map(|function| function.numbers.iter().map(|number| number.value).collect()).collect()
    }

    #[test]
    fn edits_are_made_in_the_order_of_the_text() {
        let edit = |at, with: &str| Edit { at, with: with.to_string() };
        assert_eq!(apply("abcdef", vec![edit(4..5, "E"), edit(0..1, ""), edit(2..2, "--")]), "b--cdEf");
        assert_eq!(apply("abc", vec![]), "abc");
    }

    #[test]
    fn numbers_belong_to_the_function_they_are_in() {
        let text = "fn a(x: u8) -> u8 { fn inner() -> u8 { 2_u8 } x + 0x10 + inner() }\nimpl X { fn b() { c(3); } }";
        assert_eq!(numbers(text), [vec![16], vec![2], vec![3]]);
    }

    #[test]
    fn numbers_that_types_and_patterns_depend_on_are_left_alone() {
        let text = "#[inline(never)] fn a() { const N: usize = 4; let x: [u8; 5] = [6; 7]; b::<8>(); \
                    match x[9] { 1 | 2..=3 => 10, _ => m!(11) }; }";
        assert_eq!(numbers(text), [vec![6, 9, 10]]);
    }

    #[test]
    fn a_change_keeps_the_type_and_starts_from_the_middle() {
        let text = "fn a() -> u8 { 255_u8 }\nfn middle() -> u32 { 7 }\nfn that_does_nothing() {}\n";
        let changed: Vec<String> = changes(text).unwrap().into_iter().map(|edit| apply(text, vec![edit])).collect();
        assert_eq!(changed[0], text.replace("{ 7 }", "{ 8 }"));
        assert_eq!(changed[1], text.replace("255_u8", "254u8"));
        assert_eq!(changed[2], text.replace("{ 7 }", "{ ::std::hint::black_box(1_u32); 7 }"));
        assert_eq!(changed.len(), 5);
    }

    #[test]
    fn what_stands_in_front_of_the_source_moves_nothing() {
        for before in ["", "\u{feff}", "#!/usr/bin/env run\n", "\u{feff}#!/usr/bin/env run\n", "// ä\r\n"] {
            let text = format!("{before}fn main() {{ let _ = 'ü'; f(41); }}\n");
            let edit = changes(&text).unwrap().remove(0);
            assert_eq!(&text[edit.at.clone()], "41", "{before:?}");
            assert_eq!(edit.with, "42");
        }
    }

    #[test]
    fn what_is_no_source_is_an_error_and_no_panic() {
        for text in ["fn", "fn main() {", "\"", "{}", "fn a() { 0x }", "🦀"] {
            assert!(changes(text).is_err(), "{text}");
        }
        assert_eq!(changes("").unwrap(), []);
    }
}
