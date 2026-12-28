//! The command. The library says what it does.

use std::ffi::OsString;
use std::path::Path;

use anyhow::{Result, bail};
use ori_dist::Recipe;

fn main() -> Result<()> {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let [file] = arguments.as_slice() else {
        bail!("say into which file ori is to be put: cargo run -p ori_dist -- <file>");
    };
    ori_dist::build(&Recipe::ori(), Path::new(file), &mut |line| eprintln!("{line}"))
}
