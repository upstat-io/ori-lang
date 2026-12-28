//! The command. The library says what it does.

use std::ffi::OsString;
use std::path::Path;

use anyhow::{Result, bail};
use ori_release::Source;

fn main() -> Result<()> {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let [tag, program, folder] = arguments.as_slice() else {
        bail!(
            "say what the release is called, which ori goes into it, and where it is to be put: cargo run -- <tag> <ori> <folder>"
        );
    };
    ori_release::make(&Source::here()?, &tag.to_string_lossy(), Path::new(program), Path::new(folder))
}
