//! Reads the command line as rustc does, down to the words for what is wrong with it.

use std::io::{self, ErrorKind, Read};

use rustc_errors::ErrorGuaranteed;
use rustc_session::EarlyDiagCtxt;
use rustc_session::config::{
    self, CG_OPTIONS, Input, OptionKind, OptionStability, RustcOptGroup, Z_OPTIONS, make_opt, nightly_options,
};
use rustc_session::getopts::{Fail, Matches, Options};
use rustc_span::FileName;

/// The arguments that ori was called with, without its own name. The lines of a file take the place of its name, `@name`.
pub fn given(early: &EarlyDiagCtxt) -> Vec<String> {
    let mut wrong = None;
    let mut given = vec![];
    for (at, argument) in std::env::args_os().enumerate() {
        match argument.into_string() {
            Ok(argument) => given.push(argument),
            Err(argument) => {
                wrong = Some(early.early_err(format!("argument {at} is not valid Unicode: {argument:?}")));
            }
        }
    }
    stop_if(wrong);
    let mut wrong = None;
    let mut arguments = vec![];
    for argument in given.into_iter().skip(1) {
        let Some(file) = argument.strip_prefix('@') else {
            arguments.push(argument);
            continue;
        };
        match from_file(file, &arguments) {
            Ok(lines) => arguments.extend(lines),
            Err(error) => wrong = Some(early.early_err(format!("failed to load argument file: {error}"))),
        }
    }
    stop_if(wrong);
    arguments
}

fn stop_if(wrong: Option<ErrorGuaranteed>) {
    if let Some(wrong) = wrong {
        wrong.raise_fatal();
    }
}

/// The arguments in a file: one in each line, or written as for a shell if an argument before it allows that.
fn from_file(file: &str, before: &[String]) -> Result<Vec<String>, String> {
    let is_allowed = before.iter().any(|argument| argument == "-Zshell-argfiles")
        || before.windows(2).any(|pair| pair == ["-Z", "shell-argfiles"]);
    let for_shell = file.strip_prefix("shell:").filter(|_| is_allowed);
    let path = for_shell.unwrap_or(file);
    let text = std::fs::read_to_string(path).map_err(|error| match error.kind() {
        ErrorKind::InvalidData => format!("UTF-8 error in {path}"),
        _ => format!("IO error: {path}: {error}"),
    })?;
    match for_shell {
        Some(_) => shlex::split(&text).ok_or_else(|| format!("invalid shell-style arguments in {path}")),
        None => Ok(text.lines().map(String::from).collect()),
    }
}

/// Lets the compiler stay after a build. No other compiler has this option.
pub const STAY: &str = "stay";

/// All options that do not begin with a letter such as `-C`.
pub fn known() -> Vec<RustcOptGroup> {
    let mut known = config::rustc_optgroups();
    let about = "Build again with every line on standard input";
    known.push(make_opt(OptionStability::Unstable, OptionKind::Flag, "", STAY, about, ""));
    known
}

/// Finds the options among the arguments.
pub fn parse(early: &EarlyDiagCtxt, arguments: &[String]) -> Matches {
    let known = known();
    let mut options = Options::new();
    known.iter().for_each(|option| option.apply(&mut options));
    let matches = options.parse(arguments).unwrap_or_else(|wrong| early.early_fatal(explained(&wrong, &known)));
    nightly_options::check_nightly_options(early, &matches, &known);
    matches
}

/// Says what is wrong with the arguments, and what may have been meant.
fn explained(wrong: &Fail, known: &[RustcOptGroup]) -> String {
    let said = wrong.to_string();
    match wrong {
        Fail::UnrecognizedOption(name) => {
            let codegen = CG_OPTIONS.iter().map(|option| ("C", option.name()));
            let unstable = Z_OPTIONS.iter().map(|option| ("Z", option.name()));
            match codegen.chain(unstable).find(|(_, option)| *name == option.replace('_', "-")) {
                Some((letter, _)) => format!("{said}. Did you mean `-{letter} {name}`?"),
                None => said,
            }
        }
        Fail::ArgumentMissing(name) => match known.iter().find(|option| option.name == name) {
            Some(option) => {
                let mut alone = Options::new();
                option.apply(&mut alone);
                alone.usage_with_format(|lines| lines.fold(format!("{said}\nUsage:"), |all, line| all + "\n" + &line))
            }
            None => said,
        },
        _ => said,
    }
}

/// Warns of something like `-optimize`, which names the program `ptimize`.
pub fn check_name_of_output(early: &EarlyDiagCtxt, matches: &Matches, arguments: &[String]) {
    let Some(name) = matches.opt_str("o") else { return };
    let mut glued = arguments.iter().filter_map(|argument| argument.strip_prefix('-'));
    let Some(glued) = glued.find(|argument| argument.starts_with('o') && *argument != "o") else { return };
    let known = known();
    let options = known.iter().map(|option| option.long_name()).chain(CG_OPTIONS.iter().map(|option| option.name()));
    let mut others = options.chain(["optimize", "o0", "o1", "o2", "o3", "ofast", "og", "os", "oz"]);
    if others.any(|other| other.replace('-', "_") == glued.replace('-', "_")) {
        early.early_warn("option `-o` has no space between flag name and value, which can be confusing");
        early.early_note(format!("output filename `-o {name}` is applied instead of a flag named `o{name}`"));
        early.early_help(format!("insert a space between `-o` and `{name}` if this is intentional: `-o {name}`"));
    }
}

/// The program to compile, if there is one. `-` stands for standard input.
pub fn program(early: &EarlyDiagCtxt, matches: &Matches) -> Option<Input> {
    match &matches.free[..] {
        [] => None,
        [one] if one == "-" && matches.opt_present(STAY) => {
            early.early_fatal("with `--stay`, standard input is for the next builds and cannot be the program as well")
        }
        [one] if one == "-" => {
            let mut input = String::new();
            if io::stdin().read_to_string(&mut input).is_err() {
                early.early_fatal("couldn't read from stdin, as it did not contain valid UTF-8");
            }
            Some(Input::Str { name: FileName::anon_source_code(&input), input })
        }
        [one] => Some(Input::File(one.into())),
        [one, two, ..] => early
            .early_fatal(format!("multiple input filenames provided (first two filenames are `{one}` and `{two}`)")),
    }
}
