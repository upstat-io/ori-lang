//! The machine code of a function, as `objdump` reads it.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde::Serialize;

#[derive(Serialize)]
pub struct Instruction {
    /// Its first byte, counted from the start of the function.
    at: u64,
    text: String,
    /// Where it jumps to, counted in the same way.
    #[serde(skip_serializing_if = "Option::is_none")]
    to: Option<u64>,
    /// The function that it calls.
    #[serde(skip_serializing_if = "Option::is_none")]
    calls: Option<String>,
}

/// The instructions of the function with this symbol, out of an object file.
pub fn read(object: &Path, symbol: &str) -> Result<Vec<Instruction>> {
    let told = ["--syms", "--disassemble", "--reloc", "--no-show-raw-insn", "--disassembler-options=intel", "--wide"];
    let output = Command::new("objdump").args(told).arg(object).output().context("objdump cannot be started")?;
    if !output.status.success() {
        bail!("objdump cannot read {}: {}", object.display(), String::from_utf8_lossy(&output.stderr).trim());
    }
    instructions(&String::from_utf8(output.stdout)?, symbol)
        .with_context(|| format!("objdump shows no function {symbol} in {}", object.display()))
}

fn instructions(shown: &str, symbol: &str) -> Option<Vec<Instruction>> {
    let (first, size) = shown.lines().find_map(|line| extent(line, symbol))?;
    let head = format!(" <{symbol}>:");
    let mut read: Vec<Instruction> = vec![];
    for line in shown.lines().skip_while(|line| !line.ends_with(&head)).skip(1).take_while(|line| !line.is_empty()) {
        // Three dots stand for zeros behind the function.
        let Some((at, text)) = line.split_once(":\t") else { continue };
        let at = number(at.trim())? - first;
        if at < size {
            read.push(instruction(at, text, first));
        }
    }
    Some(read)
}

/// Where a function begins and how long it is, if this line of the table of symbols is about it.
fn extent(line: &str, symbol: &str) -> Option<(u64, u64)> {
    let (before, name) = line.rsplit_once(' ')?;
    let (before, size) = before.rsplit_once('\t')?;
    (name == symbol && before.contains(" F ")).then_some(())?;
    Some((number(before.split(' ').next()?)?, number(size)?))
}

fn instruction(at: u64, text: &str, first: u64) -> Instruction {
    // What the linker still has to fill in stands behind it.
    let (text, linked) = text.split_once('\t').unwrap_or((text, ""));
    let calls =
        linked.split_once("R_X86_64_PLT32\t").map(|(_, name)| name.split('-').next().unwrap_or(name).to_string());
    let (name, operands) = text.split_once(' ').unwrap_or((text, ""));
    let operands = operands.trim();
    // A jump goes to an address, which objdump explains in angle brackets.
    let to = operands.split_once(" <").filter(|_| name.starts_with('j')).and_then(|(to, _)| number(to));
    let text = if to.is_some() || calls.is_some() {
        name.to_string()
    } else {
        format!("{name} {}", operands.replace(',', ", "))
    };
    Instruction { at, text: text.trim_end().to_string(), to: to.map(|to| to - first), calls }
}

fn number(hexadecimal: &str) -> Option<u64> {
    u64::from_str_radix(hexadecimal, 16).ok()
}
