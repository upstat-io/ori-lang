//! One large program made of our own ones: each of them becomes a module, again and again, until there are enough lines.
//!
//! In every copy after the first, all numbers are others. So no function is there twice, and a compiler gains nothing by
//! noticing that two are the same. A copy like that would calculate nonsense or never end, so it is built and never runs.

use std::path::Path;

use anyhow::{Context, Result};
use syn::Item;

use crate::files::{sources, stem};
use crate::source::{Edit, Parsed, apply};
use crate::tables::{self, Large};

/// What the crate consists of besides the programs. Nothing is said about the numbers that do not fit any more.
const HEAD: &str = "#![no_std]
#![no_main]
#![allow(warnings, arithmetic_overflow, overflowing_literals, unconditional_panic)]

unsafe extern \"C\" {
    safe fn getppid() -> i32;
}

/// No process has a parent with a number below zero, but no compiler can know that. What depends on this has to be
/// built, and never runs.
fn never() -> bool {
    getppid() < 0
}
";

/// One of the programs.
struct Part {
    /// What its modules are called, without the number of the copy.
    name: String,
    text: String,
    parsed: Parsed,
    runs: bool,
}

/// Reads all programs in the folder and writes the large one.
pub fn write(folder: &Path, settings: &Large) -> Result<String> {
    let read = |file: &Path| std::fs::read_to_string(file).with_context(|| format!("cannot read {}", file.display()));
    let shared = shared(&read(&folder.join("shared/mod.rs"))?, &read(&folder.join("shared/numbers.rs"))?)?;
    let programs = sources(folder)?.iter().map(|file| Ok((stem(file)?, read(file)?))).collect::<Result<Vec<_>>>()?;
    combine(&programs, &shared, settings)
}

/// The module that all programs share, with the one inside it.
fn shared(module: &str, numbers: &str) -> Result<String> {
    let parsed = Parsed::new(module)?;
    let inner = declaration(&parsed, "numbers").context("the shared module does not have the one for numbers")?;
    Ok(apply(module, vec![Edit { at: inner, with: format!("mod numbers {{\n{numbers}}}") }]))
}

/// Where a module is declared whose text lies in another file, without the word that makes it public.
fn declaration(parsed: &Parsed, name: &str) -> Option<std::ops::Range<usize>> {
    parsed.file.items.iter().find_map(|item| match item {
        Item::Mod(module) if module.ident == name && module.content.is_none() => {
            Some(parsed.place(&module.mod_token).start..parsed.place(module).end)
        }
        _ => None,
    })
}

fn combine(programs: &[(String, String)], shared: &str, settings: &Large) -> Result<String> {
    tables::all_there("only_built", &settings.only_built, programs.iter().map(|(name, _)| name))?;
    let part = |(at, (name, text)): (usize, &(String, String))| {
        let plain: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let parsed = Parsed::new(text).with_context(|| name.clone())?;
        Ok(Part {
            name: format!("p{at}_{plain}"),
            text: text.clone(),
            parsed,
            runs: !settings.only_built.contains(name),
        })
    };
    let parts: Vec<Part> = programs.iter().enumerate().map(part).collect::<Result<_>>()?;
    let mut large = format!("{HEAD}\nmod shared {{\n{shared}}}\n");
    let mut lines = large.lines().count();
    let mut copies = 0;
    // However few lines are asked for, every program is there once.
    while copies == 0 || lines < settings.lines {
        let copy = copy(&parts, copies)?;
        lines += copy.lines().count();
        large.push_str(&copy);
        copies += 1;
    }
    let later: String = (1..copies).map(|number| format!("        failed += copy_{number}();\n")).collect();
    large.push_str(&format!(
        "\n#[unsafe(no_mangle)]\nextern \"C\" fn main() -> i32 {{\n    let mut failed = copy_0();\n    if never() {{\n{later}    }}\n    failed\n}}\n"
    ));
    Ok(large)
}

/// All programs once more, and a function that runs them.
fn copy(parts: &[Part], number: usize) -> Result<String> {
    let mut text = String::new();
    let mut calls = String::new();
    for part in parts {
        let name = format!("{}_copy_{number}", part.name);
        text.push_str(&format!("\nmod {name} {{\n{}}}\n", part.as_module(number)?));
        calls.push_str(&if part.runs {
            format!("    failed += {name}::main();\n")
        } else {
            format!("    if never() {{\n        failed += {name}::main();\n    }}\n")
        });
    }
    Ok(format!("{text}\nfn copy_{number}() -> i32 {{\n    let mut failed = 0;\n{calls}    failed\n}}\n"))
}

impl Part {
    /// Its text as the inside of a module, with every number made larger by the number of the copy.
    fn as_module(&self, copy: usize) -> Result<String> {
        let file = &self.parsed.file;
        let mut edits = vec![];
        // What says that it is a program without the standard library, now stands at the top of the whole.
        for attribute in file.attrs.iter().filter(|attribute| !attribute.path().is_ident("doc")) {
            edits.push(Edit { at: self.parsed.place(attribute), with: String::new() });
        }
        let shared = declaration(&self.parsed, "shared").context("it does not use the shared module")?;
        edits.push(Edit { at: shared, with: "use crate::shared;".to_string() });
        let main = file.items.iter().find_map(|item| match item {
            Item::Fn(function) if function.sig.ident == "main" => Some(function),
            _ => None,
        });
        let main = main.with_context(|| format!("{} has no main function", self.name))?;
        for attribute in main.attrs.iter().filter(|attribute| attribute.path().is_ident("unsafe")) {
            edits.push(Edit { at: self.parsed.place(attribute), with: String::new() });
        }
        let abi = main.sig.abi.as_ref().context("the main function is no function of C")?;
        let named = self.parsed.place(abi).start..self.parsed.place(&main.sig.ident).end;
        edits.push(Edit { at: named, with: "pub fn main".to_string() });
        if copy > 0 {
            let functions = self.parsed.functions();
            let numbers = functions.iter().flat_map(|function| &function.numbers);
            edits.extend(numbers.map(|number| number.becomes(number.value.saturating_add(copy as u128))));
        }
        Ok(apply(&self.text, edits))
    }
}
