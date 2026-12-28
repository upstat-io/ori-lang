//! Calls other programs.

use std::process::{Command, Stdio};

use anyhow::{Context, Result, ensure};

/// What a program prints. It has to succeed. What goes wrong it says itself.
pub fn output(command: &mut Command) -> Result<String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let output = command.stderr(Stdio::inherit()).output().with_context(|| format!("cannot start {name}"))?;
    ensure!(output.status.success(), "{name} fails with {}", output.status);
    String::from_utf8(output.stdout).with_context(|| format!("{name} does not print text"))
}
