//! Runs passes on the graphs in a file and writes what becomes of them into another one.
//!
//! ```text
//! ori_passes IN OUT PASS...
//! ```
//!
//! `ori -C save-temps` writes such a file, and with `-C no-prepopulate-passes` one that no pass has seen. So what a pass
//! does to a program can be looked at by itself, and one that is new needs no other compiler to be tried.

use std::error::Error;
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;

use ori_graph::{Checker, File, Module};
use ori_passes::{Sequence, described};

fn main() -> ExitCode {
    let given: Vec<OsString> = std::env::args_os().skip(1).collect();
    let done = match &given[..] {
        [from, to, passes @ ..] => run(from.as_ref(), to.as_ref(), passes),
        _ => Err(format!("it takes a file to read, one to write, and any number of passes: {}", described()).into()),
    };
    let Err(error) = done else { return ExitCode::SUCCESS };
    eprintln!("error: {error}");
    ExitCode::FAILURE
}

fn run(from: &Path, to: &Path, passes: &[OsString]) -> Result<(), Box<dyn Error>> {
    let names: Vec<_> = passes.iter().map(|name| name.to_string_lossy()).collect();
    let mut passes = Sequence::new(&names.iter().map(AsRef::as_ref).collect::<Vec<_>>())?;
    let file = File::open(from).map_err(|error| format!("`{}` cannot be used: {error}", from.display()))?;
    let (graphs, mut checker, mut changed) = (file.view(), Checker::default(), Module::default());
    for at in 0..graphs.len() {
        let (item, graph) = (graphs.item(at), graphs.graph(at));
        // Whoever has written the file need not be this compiler.
        checker.check(&graph).map_err(|broken| format!("the graph of `{}` breaks a rule: {broken}", item.path))?;
        changed.add(item, &passes.run(&graph));
    }
    changed.save(to).map_err(|error| format!("`{}` cannot be written: {error}", to.display()))?;
    Ok(())
}
