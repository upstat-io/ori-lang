//! Answers what the command line asks about the compiler itself.

use rustc_feature::find_gated_cfg;
use rustc_lint::unerased_lint_store;
use rustc_session::Session;
use rustc_session::config::{CG_OPTIONS, OptionDesc, PrintKind, Z_OPTIONS, host_tuple, nightly_options};
use rustc_session::getopts::{Matches, Options};
use rustc_session::lint::Lint;

use crate::requests::{Treatment, treatment};
use crate::{arguments, missing, requests};

/// The version. With `-v`, also what build scripts and Cargo look for: which Rust ori understands, and on which machine.
pub fn version(is_verbose: bool) -> String {
    let short = format!("ori {} (front end of rustc {})\n", env!("CARGO_PKG_VERSION"), env!("CFG_VERSION"));
    if !is_verbose {
        return short;
    }
    let (hash, date, release) = (env!("CFG_VER_HASH"), env!("CFG_VER_DATE"), env!("CFG_RELEASE"));
    let host = host_tuple();
    format!("{short}binary: ori\ncommit-hash: {hash}\ncommit-date: {date}\nhost: {host}\nrelease: {release}\n")
}

/// The descriptions of options that are asked for, in the order in which they are.
pub fn help(matches: &Matches, has_arguments: bool) -> Option<String> {
    if matches.opt_strs("W").iter().any(|lint| lint == "all") {
        return Some(WALL.into());
    }
    let place_of = |letter: &str| matches.opt_strs_pos(letter).into_iter().find(|(_, option)| option == "help");
    let usage_at = matches.opt_positions("help").first().copied().or_else(|| (!has_arguments).then_some(0));
    let mut asked: Vec<(usize, String)> = vec![];
    asked.extend(usage_at.map(|at| (at, usage(matches))));
    asked.extend(place_of("Z").map(|(at, _)| (at, options("Z", Z_OPTIONS))));
    asked.extend(place_of("C").map(|(at, _)| (at, options("C", CG_OPTIONS))));
    asked.sort_by_key(|(at, _)| *at);
    (!asked.is_empty()).then(|| asked.into_iter().map(|(_, text)| text).collect())
}

const WALL: &str = "
The flag `-Wall` does not exist in `ori`. Most useful lints are enabled by
default. Use `ori -W help` to see all available lints. It's more common to put
warning settings in the crate root using `#![warn(LINT_NAME)]` instead of using
the command line flag directly.

";

fn usage(matches: &Matches) -> String {
    let is_verbose = matches.opt_present("verbose");
    let is_shown = |is_rare: bool, is_stable: bool| {
        (is_verbose || !is_rare) && (is_stable || nightly_options::is_unstable_enabled(matches))
    };
    let mut options = Options::new();
    for option in arguments::known().iter().filter(|option| is_shown(option.is_verbose_help_only, option.is_stable())) {
        option.apply(&mut options);
    }
    let mut text = options.usage("Usage: ori [OPTIONS] INPUT");
    if is_verbose {
        text += "    @path               Read newline separated options from `path`\n";
    }
    text += "\nAdditional help:\n    -C help             Print codegen options\n";
    text += "    -W help             Print 'lint' options and default settings\n";
    if nightly_options::match_is_nightly_build(matches) {
        text += "    -Z help             Print unstable compiler options\n";
    }
    if !is_verbose {
        text += "    --help -v           Print the full set of options ori accepts\n";
    }
    text + "\n"
}

/// All options behind one letter, sorted by what ori does with them.
fn options<T>(letter: &str, all: &[OptionDesc<T>]) -> String {
    let groups = [
        (Treatment::Followed, "These options do what they say"),
        (Treatment::Partly, "These decide what a program checks, and do not make it faster or smaller yet"),
        (Treatment::WithoutEffect, "These change nothing yet, since they are about speed, size or debug information"),
        (Treatment::OnlyDefault, "These may only be given with the value that says how it is in ori anyway"),
        (Treatment::Refused, "ori does not support these yet"),
    ];
    let width = all.iter().map(|option| option.name().len()).max().unwrap_or(0);
    let mut text = String::new();
    for (treated, title) in groups {
        let of_group = all.iter().filter(|option| !option.is_removed()).filter_map(|option| {
            let name = option.name().replace('_', "-");
            let line = format!("    -{letter} {name:>width$}=val -- {}\n", option.desc());
            (treatment(letter, &name) == treated).then_some(line)
        });
        let of_group: String = of_group.collect();
        if !of_group.is_empty() {
            text += &format!("\n{title}:\n\n{of_group}");
        }
    }
    text
}

/// All lints, and the groups that they are in.
pub fn lints(sess: &Session) -> String {
    let store = unerased_lint_store(sess);
    let name_of = |lint: &Lint| lint.name_lower().replace('_', "-");
    let level_of = |lint: &Lint| lint.default_level(sess.edition());
    let mut lints = store.get_lints().to_vec();
    lints.sort_by_cached_key(|lint| (level_of(lint), lint.name));
    let mut groups: Vec<(&str, Vec<String>)> = store
        .get_lint_groups()
        .map(|(name, lints, _)| (name, lints.iter().map(|lint| name_of(lint.lint)).collect()))
        .collect();
    groups.sort_by_key(|(name, _)| *name);

    let mut text = String::from(LEVELS);
    let width = lints.iter().map(|lint| lint.name.len()).max().unwrap_or(0);
    text += &format!("Lint checks provided by rustc:\n\n    {:>width$}  default  meaning\n", "name");
    text += &format!("    {:>width$}  -------  -------\n", "----");
    for lint in &lints {
        text += &format!("    {:>width$}  {:7.7}  {}\n", name_of(lint), level_of(lint).as_str(), lint.desc);
    }
    let width = groups.iter().map(|(name, _)| name.len()).max().unwrap_or(0).max("warnings".len());
    text += &format!("\n\nLint groups provided by rustc:\n\n    {:>width$}  sub-lints\n", "name");
    text += &format!("    {:>width$}  ---------\n", "----");
    text += &format!("    {:>width$}  all lints that are set to issue warnings\n", "warnings");
    for (name, lints) in groups {
        text += &format!("    {:>width$}  {}\n", name.to_lowercase().replace('_', "-"), lints.join(", "));
    }
    let missing: Vec<String> = missing::lints().map(name_of).collect();
    text + &format!("\n\nori does not look for these yet: {}\n", missing.join(", "))
}

const LEVELS: &str = "
Available lint options:
    -W <foo>           Warn about <foo>
    -A <foo>           Allow <foo>
    -D <foo>           Deny <foo>
    -F <foo>           Forbid <foo> (deny <foo> and all attempts to override)


";

/// Answers each `--print`. Ends the session at the first one that has no answer yet.
pub fn answer(sess: &Session) {
    for question in &sess.opts.prints {
        let answer = match question.kind {
            PrintKind::Cfg => {
                requests::check_processor(sess);
                configuration(sess)
            }
            kind => sess.dcx().fatal(format!("ori does not support `--print={kind}` yet")),
        };
        question.out.overwrite(&answer, sess);
    }
}

/// Everything that `cfg` is true for, in the order of the alphabet.
fn configuration(sess: &Session) -> String {
    let is_visible = |name| sess.is_nightly_build() || find_gated_cfg(|gated| gated == name).is_none();
    let visible = sess.config.iter().filter(|(name, _)| is_visible(*name));
    let mut lines: Vec<String> = visible
        .map(|(name, value)| match value {
            Some(value) => format!("{name}=\"{value}\"\n"),
            None => format!("{name}\n"),
        })
        .collect();
    lines.sort();
    lines.concat()
}
