//! A compiler that stays says and makes the same as one that has just been started, whatever has changed since the last
//! build. And if that is only what is inside of one function, it builds that function and nothing else.
//!
//! Only the program is not the same byte for byte, since code that was there before stays where it is. It has to be made
//! of the same functions, and to do the same.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

mod support;

use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use ori_samples::{Random, Versions};
use support::{Folder, Seen, at_most, for_each, ori, program, root, run, sources};

/// What came of a build.
struct Made {
    messages: String,
    /// Every file in the folder for the results but the program, in the order of their names.
    files: Vec<(String, Vec<u8>)>,
    /// What there is to see when the program runs, if there is one.
    seen: Option<Seen>,
    /// How many calls in it lead to code that has moved since it was made.
    moved: usize,
}

/// A crate that lies in a folder of its own, and a compiler that stays with it.
struct Staying {
    folder: PathBuf,
    options: &'static [&'static str],
    process: Child,
    asks: Option<ChildStdin>,
    says: BufReader<ChildStdout>,
    /// How many bytes of its messages are about earlier builds.
    read: usize,
    /// How many calls in all of its programs led to code that had moved.
    moved: usize,
}

impl Staying {
    /// Starts the compiler, which begins with a build.
    fn start(folder: &Path) -> Staying {
        Self::start_with(&[], folder)
    }

    fn start_with(options: &'static [&'static str], folder: &Path) -> Staying {
        fs::create_dir(folder.join("made")).unwrap();
        let mut command = Self::command(options, folder);
        let mut process = at_most(600, command.arg("--stay"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(File::create(folder.join("messages")).unwrap())
            .spawn()
            .unwrap();
        let (asks, says) = (process.stdin.take(), BufReader::new(process.stdout.take().unwrap()));
        Staying { folder: folder.into(), options, process, asks, says, read: 0, moved: 0 }
    }

    /// Both compilers are given the same command, and put their files into the same place one after the other.
    fn command(options: &[&str], folder: &Path) -> Command {
        let mut command = ori();
        command.args(options).args(["--crate-name", "program", "--emit", "dep-info,obj,link", "--out-dir"]);
        command.arg(folder.join("made")).arg(folder.join("main.rs"));
        command
    }

    fn ask(&mut self) {
        self.asks.as_mut().unwrap().write_all(b"\n").unwrap();
    }

    /// Waits for the end of a build, and compares what came of it with what a compiler makes that has just been started.
    /// Gives what has been built, in the words of the one that stays.
    fn compare(&mut self) -> Result<String, String> {
        let mut said = String::new();
        self.says.read_line(&mut said).unwrap();
        let messages = fs::read_to_string(self.folder.join("messages")).unwrap();
        let new = messages[self.read..].to_string();
        self.read = messages.len();
        let made = self.take(new).map_err(|problem| format!("it said {said:?}: {problem}"))?;
        self.moved += made.moved;
        let output = at_most(60, &Self::command(self.options, &self.folder)).output().unwrap();
        let expected = self.take(String::from_utf8(output.stderr).unwrap())?;

        let said = said.trim_end();
        if said != "failed" && !said.starts_with("built ") || (said == "failed") == output.status.success() {
            return Err(format!("it said {said:?} and\n{}and not\n{}", made.messages, expected.messages));
        }
        if made.messages != expected.messages {
            return Err(format!("it said {said:?} and\n{}\nand not\n{}", made.messages, expected.messages));
        }
        let names = |made: &Made| made.files.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>();
        if names(&made) != names(&expected) {
            return Err(format!("it said {said:?} and made {:?} and not {:?}", names(&made), names(&expected)));
        }
        if let Some(((name, _), _)) = made.files.iter().zip(&expected.files).find(|(made, expected)| made != expected) {
            return Err(format!("it said {said:?}, but {name} is not the same"));
        }
        if made.seen != expected.seen {
            return Err(format!("it said {said:?}, and the program gives {:?}, not {:?}", made.seen, expected.seen));
        }
        Ok(said.to_string())
    }

    /// Reads the files that a compiler has made, runs the program, and removes all of them, so that the next one has to
    /// make them again. Fails if the program is not made of the functions that are in the object file.
    fn take(&self, messages: String) -> Result<Made, String> {
        let entries = fs::read_dir(self.folder.join("made")).unwrap();
        let mut paths: Vec<PathBuf> = entries.map(|entry| entry.unwrap().path()).collect();
        paths.sort();
        let program = paths.iter().position(|path| path.ends_with("program")).map(|at| paths.remove(at));
        let seen = program.as_ref().map(|program| run(program)).transpose()?;
        let take = |path: PathBuf| {
            let bytes = fs::read(&path).unwrap();
            fs::remove_file(&path).unwrap();
            (path.file_name().unwrap().to_str().unwrap().to_string(), bytes)
        };
        let program = program.map(take);
        let files: Vec<(String, Vec<u8>)> = paths.into_iter().map(take).collect();
        let mut moved = 0;
        if let Some((_, program)) = program {
            let (_, object) = files.iter().find(|(name, _)| name == "program.o").ok_or("there is no object file")?;
            moved = program::check(&program, object)?;
        }
        Ok(Made { messages, files, seen, moved })
    }

    /// How many bytes of memory the compiler has.
    fn holds(&self) -> usize {
        const PAGE: usize = 4096;
        // What was started is the program that ends it if it takes too long.
        let started = self.process.id();
        let compiler = fs::read_to_string(format!("/proc/{started}/task/{started}/children")).unwrap();
        let pages = fs::read_to_string(format!("/proc/{}/statm", compiler.trim())).unwrap();
        pages.split(' ').nth(1).unwrap().parse::<usize>().unwrap() * PAGE
    }

    /// Lets the compiler end, as it does when nobody can ask for anything more. Tells whether it ends well.
    fn end(mut self) -> bool {
        drop(self.asks.take());
        let mut rest = String::new();
        self.says.read_line(&mut rest).unwrap();
        assert_eq!(rest, "");
        self.process.wait().unwrap().success()
    }
}

impl Drop for Staying {
    fn drop(&mut self) {
        // If a test fails, nobody has let it end yet.
        drop(self.asks.take());
        #[expect(clippy::let_underscore_must_use, reason = "whether it ended well, only `end` asks")]
        let _ = self.process.wait();
    }
}

/// The folder of a crate. The module that all programs use is there already.
fn folder_with(shared: &Path, path: PathBuf) -> PathBuf {
    fs::create_dir_all(path.join("shared")).unwrap();
    for file in sources(shared) {
        fs::copy(&file, path.join("shared").join(file.file_name().unwrap())).unwrap();
    }
    path
}

fn programs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs")
}

const MAIN: &str = "#![no_std]
#![no_main]

mod shapes;
mod shared;

use shapes::{area, edge};
use shared::show;

fn twice(x: i32) -> i32 {
    x * 2
}

/// Adds up a few numbers.
fn sum(to: i32) -> i32 {
    let mut sum = 0;
    let mut at = 0;
    while at < to {
        sum += twice(at);
        at += 1;
    }
    sum
}

macro_rules! constant {
    ($name:ident, $value:expr) => {
        fn $name() -> i32 { $value }
    };
}

macro_rules! is_zero {
    ($number:expr) => { $number == 0 };
}

mod inner {
    pub fn last(n: u32) -> u32 {
        if n == 0 { 0 } else { n % 10 }
    }

    pub mod deeper {
        pub fn half(n: i32) -> i32 { n / 2 }  pub fn next(n: i32) -> i32 { n + 1 }
    }
}

constant!(seven, 7);

#[inline]
fn with_attribute() -> i32 {
    if is_zero!(seven()) { 0 } else { seven() + 1 }
}

fn report() {
    show(sum(10) as i64);
    show(area(3, 4) as i64);
    show(edge(3) as i64);
    show(inner::last(127) as i64);
    show(inner::deeper::half(9) as i64);
    show(inner::deeper::next(9) as i64);
    show(with_attribute() as i64);
}

#[unsafe(no_mangle)]
extern \"C\" fn main() -> i32 {
    report();
    shared::line();
    0
}
";

const SHAPES: &str = "pub fn area(width: i32, height: i32) -> i32 {
    width * height
}

pub fn edge(length: i32) -> i32 {
    4 * length
}
";

enum Edit {
    /// In a file, one piece of text takes the place of another that is there once.
    Swap(&'static str, &'static str, &'static str),
    /// Somebody writes a file as it is.
    Save(&'static str),
    Create(&'static str, &'static str),
    Remove(&'static str),
}

use Edit::{Create, Remove, Save, Swap};

/// What changes before a build, and what is built then.
const STEPS: &[(&[Edit], &str)] = &[
    // What is between the braces of one function.
    (&[], "built nothing"),
    (&[Save("main.rs")], "built nothing"),
    (&[Save("shapes.rs"), Swap("main.rs", "x * 2", "x * 3")], "built only twice"),
    (&[Swap("main.rs", "x * 3", "x * 3 + 1")], "built only twice"),
    (&[Swap("shapes.rs", "width * height", "let area = width * height;\n    area")], "built only shapes::area"),
    (&[Swap("main.rs", "n % 10", "n % 100")], "built only inner::last"),
    (&[Swap("main.rs", "{ n / 2 }", "{ n / 4 }")], "built only inner::deeper::half"),
    (&[Swap("main.rs", "{ n + 1 }", "{ n + 2 }")], "built only inner::deeper::next"),
    (&[Swap("main.rs", "{ n / 4 }", "{/* die Hälfte */n / 2}")], "built only inner::deeper::half"),
    (&[Swap("main.rs", "Hälfte", "Hölfte")], "built only inner::deeper::half"),
    (&[Swap("main.rs", "{/* die Hölfte */n / 2}", "{ n / 2 }")], "built only inner::deeper::half"),
    (&[Swap("main.rs", "    x * 3 + 1\n", "    // Not twice.\n    let y = x; {\n y + 1 }\n")], "built only twice"),
    // More calls, fewer of them, and calls of the function itself.
    (&[Swap("main.rs", "sum += twice(at);", "sum += twice(at) + area(at, 2);")], "built only sum"),
    (&[Swap("main.rs", "sum += twice(at) + area(at, 2);", "sum += twice(twice(at));")], "built only sum"),
    (&[Swap("main.rs", "y + 1 }", "if y > 3 { twice(y - 1) } else { 1 } }")], "built only twice"),
    (&[Swap("main.rs", "twice(y - 1)", "y")], "built only twice"),
    (&[Swap("shapes.rs", "    area\n", "    crate::shared::show(1);\n    area\n")], "built only shapes::area"),
    (&[Swap("shapes.rs", "    crate::shared::show(1);\n", "")], "built only shapes::area"),
    (&[], "built nothing"),
    // Two functions at once, in one file or in two.
    (&[Swap("main.rs", "n % 100", "n % 10"), Swap("main.rs", "{ n + 2 }", "{ n + 1 }")], "built all"),
    (&[Swap("main.rs", "n % 10", "n % 100"), Swap("shapes.rs", "    area\n", "    area + 1\n")], "built all"),
    (&[Swap("main.rs", "n % 100", "n % 10")], "built only inner::last"),
    // Something else than a body.
    (&[Swap("main.rs", "Adds up a few numbers.", "Adds up some numbers.")], "built all"),
    (&[Swap("main.rs", "sum(to: i32) -> i32 {", "sum(mut to: i32) -> i32 {\n    to += 1;")], "built all"),
    (&[Swap("shapes.rs", "width: i32, height: i32", "height: i32, width: i32")], "built all"),
    (&[Swap("main.rs", "seven, 7", "seven, 8")], "built all"),
    // A function that uses a macro, and one that a macro has written.
    (&[Swap("main.rs", "seven() + 1", "seven() + 2")], "built only with_attribute"),
    (&[Swap("main.rs", "{ $value }", "{ $value + 1 }")], "built all"),
    // A body that uses a macro, before and after the change.
    (&[Swap("main.rs", "if n == 0", "if is_zero!(n)")], "built only inner::last"),
    (&[Swap("main.rs", "if is_zero!(n)", "if is_zero!(n - 1)")], "built only inner::last"),
    (&[Swap("main.rs", "if is_zero!(n - 1)", "if n == 0")], "built only inner::last"),
    (&[Swap("main.rs", "n % 10", "n % 100")], "built only inner::last"),
    // One with a function inside.
    (&[Swap("main.rs", "{ n % 100 }", "{ fn ten() -> u32 { 10 } n % ten() }")], "built all"),
    (&[Swap("main.rs", "{ 10 }", "{ 11 }")], "built all"),
    (&[Swap("main.rs", "{ fn ten() -> u32 { 11 } n % ten() }", "{ n % 10 }")], "built all"),
    // Text that ends the function early, or takes what follows for a part of it.
    (&[Swap("main.rs", "{ n / 2 }", "{ n / 2 } fn other() -> i32 { 3 }")], "built all"),
    (&[Swap("main.rs", " fn other() -> i32 { 3 }", "")], "built all"),
    (&[Swap("main.rs", "{ n / 2 }", "{ n / 2 // }")], "failed"),
    (&[Swap("main.rs", "{ n / 2 // }", "{ n / 2 }")], "built all"),
    (&[Swap("main.rs", "{ n / 2 }", "{ n / 2 /* }")], "failed"),
    (&[Swap("main.rs", "{ n / 2 /* }", "{ n / 2 }")], "built all"),
    (&[Swap("main.rs", "{ n / 2 }", "{ n / 2")], "failed"),
    (&[Swap("main.rs", "{ n / 2 ", "{ n / 2 } ")], "built all"),
    // Mistakes in a body.
    (&[Swap("main.rs", "n + 1", "n + 1u8")], "failed"),
    (&[Swap("main.rs", "n + 1u8", "n + one")], "failed"),
    (&[Swap("main.rs", "n + one", "n + 1; let y: i32; y")], "failed"),
    (&[Swap("main.rs", "n + 1; let y: i32; y", "n + super::super::shapes::nothing(1)")], "failed"),
    (&[Swap("main.rs", "n + super::super::shapes::nothing(1)", "n + 1.0 as i32")], "failed"),
    (&[Swap("main.rs", "n + 1.0 as i32", "n + 1")], "built all"),
    (&[Swap("main.rs", "n + 1", "n + 2")], "built only inner::deeper::next"),
    // Warnings about a body. They are all shown again with every build.
    (&[Swap("main.rs", "n + 2", "(n + 2)")], "built all"),
    (&[Swap("shapes.rs", "4 * length", "length * 4")], "built all"),
    (&[Swap("main.rs", "(n + 2)", "unsafe { n + 2 }")], "built all"),
    (&[Swap("main.rs", "unsafe { n + 2 }", "return n; n + 2")], "built all"),
    (&[Swap("main.rs", "return n; n + 2", "let N = n; N + 2")], "built all"),
    (&[Swap("main.rs", "let N = n; N + 2", "#[allow(non_snake_case)] let N = n; N + 2")], "built all"),
    (&[Swap("main.rs", "#[allow(non_snake_case)] let N = n; N + 2", "n + 2")], "built only inner::deeper::next"),
    (&[Swap("shapes.rs", "length * 4", "4 * length")], "built only shapes::edge"),
    // A function that nobody calls any more, and names that are not needed any more.
    (&[Swap("main.rs", "    show(inner::deeper::next(9) as i64);\n", "")], "built all"),
    (&[Swap("main.rs", "    show(edge(3) as i64);\n", "    show(inner::deeper::next(9) as i64);\n")], "built all"),
    (&[Swap("main.rs", "    show(inner::last", "    show(edge(3) as i64);\n    show(inner::last")], "built all"),
    (&[Swap("main.rs", "twice(twice(at))", "at")], "built all"),
    (&[Swap("main.rs", "sum += at", "sum += twice(at) + area(at, 1)")], "built all"),
    (&[Swap("main.rs", " + area(at, 1)", "")], "built only sum"),
    // The last version of each function is the one that counts.
    (&[Swap("main.rs", "sum += twice(at)", "sum += area(at, 1); twice(at)")], "built only sum"),
    (&[Swap("main.rs", "sum += area(at, 1); twice(at)", "sum += area(at, 1)")], "built all"),
    (&[Swap("main.rs", "sum += area(at, 1)", "sum += twice(at)")], "built all"),
    (&[Swap("main.rs", "sum += twice(at)", "sum += twice(at) + area(at, 1)")], "built only sum"),
    (&[Swap("main.rs", "    show(area(3, 4) as i64);\n", "")], "built only report"),
    (&[Swap("main.rs", "sum += twice(at) + area(at, 1)", "sum += twice(at)")], "built all"),
    (&[Swap("main.rs", "sum += twice(at)", "sum += twice(at) + area(at, 1)")], "built all"),
    // A file that is there twice.
    (&[Swap("main.rs", "mod shared;", "#[path = \"shapes.rs\"]\npub mod again;\nmod shared;")], "built all"),
    (&[Swap("shapes.rs", "4 * length", "5 * length")], "built all"),
    (&[Swap("main.rs", "#[path = \"shapes.rs\"]\npub mod again;\n", "")], "built all"),
    (&[Swap("shapes.rs", "5 * length", "6 * length")], "built only shapes::edge"),
    // Other files that come and go.
    (&[Create("shapes/mod.rs", "")], "failed"),
    (&[Remove("shapes/mod.rs")], "built all"),
    (&[Swap("shapes.rs", "6 * length", "7 * length")], "built only shapes::edge"),
    (&[Remove("shapes.rs")], "failed"),
    (&[Create("shapes.rs", SHAPES)], "built all"),
    (&[Swap("shapes.rs", "4 * length\n}\n", "4 * length\r\n}\r\n")], "built all"),
    (&[Swap("shapes.rs", "width * height", "height * width")], "built all"),
];

/// Goes through all steps with one compiler, and lets it end.
fn follow(name: &str, options: &'static [&'static str], main: &str, steps: &[(&[Edit], &str)]) {
    let folder = Folder::new(name);
    let path = folder_with(&programs().join("shared"), folder.file("crate"));
    fs::write(path.join("main.rs"), main).unwrap();
    fs::write(path.join("shapes.rs"), SHAPES).unwrap();
    let mut staying = Staying::start_with(options, &path);
    assert_eq!(staying.compare().as_deref(), Ok("built all"));
    for (at, (edits, expected)) in steps.iter().enumerate() {
        let write = |file: &str, text: String| {
            if at % 2 == 0 {
                return fs::write(path.join(file), text).unwrap();
            }
            // Many editors put a new file in the place of the old one.
            fs::write(path.join("unfinished"), text).unwrap();
            fs::rename(path.join("unfinished"), path.join(file)).unwrap();
        };
        for edit in *edits {
            match edit {
                Swap(file, old, new) => {
                    let text = fs::read_to_string(path.join(file)).unwrap();
                    assert_eq!(text.matches(old).count(), 1, "step {at}: {old:?} in\n{text}");
                    write(file, text.replace(old, new));
                }
                Save(file) => write(file, fs::read_to_string(path.join(file)).unwrap()),
                Create(file, text) => {
                    fs::create_dir_all(path.join(file).parent().unwrap()).unwrap();
                    fs::write(path.join(file), text).unwrap();
                }
                Remove(file) => fs::remove_file(path.join(file)).unwrap(),
            }
        }
        staying.ask();
        match staying.compare() {
            Ok(said) => assert_eq!(said, *expected, "step {at}"),
            Err(problem) => panic!("step {at}, which should give {expected:?}: {problem}"),
        }
    }
    assert!(staying.moved > 0, "a function that had become longer never got another place");
    assert!(staying.end());
}

#[test]
fn every_change_makes_what_a_new_compiler_makes() {
    follow("stays", &[], MAIN, STEPS);
}

/// Cargo asks for debug information in every debug build, and each time ori says that there is none.
#[test]
fn what_is_said_about_the_command_line_makes_no_build_bigger() {
    follow(
        "stays-remark",
        &["-C", "debuginfo=2"],
        MAIN,
        &[
            (&[], "built nothing"),
            (&[Swap("main.rs", "x * 2", "x * 3 + 1")], "built only twice"),
            (&[Swap("shapes.rs", "width * height", "height * width + 1")], "built only shapes::area"),
            (&[Swap("main.rs", "seven, 7", "seven, 8")], "built all"),
            (&[Swap("main.rs", "x * 3 + 1", "x * 3")], "built only twice"),
            // Together with a warning about the crate.
            (&[Swap("main.rs", "x * 3", "(x * 3)")], "built all"),
            (&[], "built all"),
            (&[Swap("main.rs", "(x * 3)", "x * three")], "failed"),
            (&[Swap("main.rs", "x * three", "x * 3")], "built all"),
            (&[Swap("main.rs", "x * 3", "x * 2")], "built only twice"),
        ],
    );
}

const TELLING: &str = "#![no_std]
#![no_main]

mod shapes;
mod shared;

use shared::show;

macro_rules! here {
    () => { line!() * 100 + column!() };
}

fn before() -> i32 {
    1
}

fn told() -> u32 {
    line!() * 100 + column!()
}

fn left() -> i32 { 2 } fn right() -> u32 { /* é */ column!() }

fn between() -> i32 {
    3
}

fn by_a_macro() -> u32 { here!() }

fn behind() -> i32 {
    4
}

fn report() {
    show(told() as i64);
    show(right() as i64);
    show(by_a_macro() as i64);
    show((before() + left() + between() + behind()) as i64);
    show((shapes::area(3, 4) + shapes::edge(3)) as i64);
}

#[unsafe(no_mangle)]
extern \"C\" fn main() -> i32 {
    report();
    shared::line();
    0
}
";

/// A function that has not changed can still be another one, if it says where it stands.
#[test]
fn places_that_the_program_tells_are_right_after_every_build() {
    follow(
        "stays-places",
        &[],
        TELLING,
        &[
            (&[Swap("main.rs", "    1\n", "    10 + 1\n")], "built only before"),
            (&[Swap("main.rs", "    10 + 1\n", "    10\n        + 1\n")], "built all"),
            (&[Swap("main.rs", "    10\n        + 1\n", "\n    100 + 10 + 1\n")], "built only before"),
            (&[Swap("main.rs", "\n    100 + 10 + 1\n", "    1\n")], "built all"),
            // On the same line.
            (&[Swap("main.rs", "{ 2 }", "{ 3 }")], "built only left"),
            (&[Swap("main.rs", "{ 3 }", "{ 30 }")], "built all"),
            (&[Swap("main.rs", "{ 30 }", "{ /* ä */ 3 }")], "built all"),
            (&[Swap("main.rs", "/* ä */", "/* a */")], "built only left"),
            (&[Swap("main.rs", "/* a */", "\n /**/")], "built all"),
            (&[Swap("main.rs", "\n /**/", "/* */\n /**/")], "built only left"),
            (&[Swap("main.rs", "/* */\n /**/", "/* */\n /***/")], "built all"),
            // Behind some of the places and in front of others.
            (&[Swap("main.rs", "    3\n", "    6 / 2\n")], "built only between"),
            (&[Swap("main.rs", "    6 / 2\n", "    6\n        / 2\n")], "built all"),
            (&[Swap("main.rs", "    6\n        / 2\n", "    7\n        - 2\n")], "built only between"),
            // Behind all of them, and in a file that has none, where the function needs more room than before.
            (&[Swap("main.rs", "    4\n", "    {\n        4\n    }\n")], "built only behind"),
            (&[Swap("main.rs", "        4\n", "        2\n            + 2\n")], "built only behind"),
            (
                &[Swap(
                    "shapes.rs",
                    "width * height",
                    "let area = width * height;\n    (area + 7) * width / (height + 1)",
                )],
                "built only shapes::area",
            ),
            // The places move with the text in front of them.
            (&[Swap("main.rs", "    1\n", "    1000000 - 1\n")], "built only before"),
            (&[Swap("main.rs", "/* */\n /***/", "/* */\n /*+*/")], "built only left"),
            (&[Swap("main.rs", "/* */\n /*+*/", "/* */\n /*++*/")], "built all"),
            (&[Swap("main.rs", "    1000000 - 1\n", "    1\n")], "built only before"),
            (&[Swap("main.rs", "    7\n        - 2\n", "    5\n")], "built all"),
        ],
    );
}

const WITH_ATTRIBUTES: &str = "#![no_std]
#![no_main]

mod shapes;
mod shared;

use shared::show;

#[inline]
fn twice(x: i32) -> i32 {
    x * 2
}

/// Counts down.
#[cold]
#[inline(never)]
/// It calls itself.
fn down(n: i32) -> i32 {
    if n == 0 { 0 } else { 1 + down(n - 1) }
}

#[must_use] fn half(n: i32) -> i32 { n / 2 }

#[allow(unused_parens)]
fn parens(n: i32) -> i32 {
    (n + 10)
}

mod strict {
    #[warn(non_snake_case)]
    #[deny(unused_parens)]
    pub fn strict(n: i32) -> i32 {
        n + 20
    }

    #[deprecated]
    #[forbid(unsafe_code)]
    pub fn safe(n: i32) -> i32 {
        n + 30
    }
}

#[cfg(target_os = \"linux\")]
fn system() -> i32 { 40 }

#[cfg(not(target_os = \"linux\"))]
fn system() -> i32 { 50 }

#[unsafe(export_name = \"another\")]
extern \"C\" fn named(n: i32) -> i32 {
    if n > 3 { named(n - 1) } else { n }
}

#[rustfmt::skip]
fn table() -> i32 { 60+1 }

#[expect(unused_parens)]
fn expects() -> i32 { (70) }

#[cfg_attr(all(), inline)]
fn conditional() -> i32 { 80 }

#[allow(deprecated)]
fn report() {
    show((twice(1) + down(3) + half(9)) as i64);
    show((parens(1) + strict::strict(1) + strict::safe(1)) as i64);
    show((system() + named(9) + table() + expects() + conditional()) as i64);
    show((shapes::area(3, 4) + shapes::edge(3)) as i64);
}

#[unsafe(no_mangle)]
extern \"C\" fn main() -> i32 {
    report();
    shared::line();
    0
}
";

/// Whatever stands at a function holds for its new version too: which lints there are, what the function is called, and
/// whether it is there at all.
#[test]
fn a_function_takes_its_attributes_along() {
    follow(
        "stays-attributes",
        &[],
        WITH_ATTRIBUTES,
        &[
            (&[Swap("main.rs", "    0\n}", "    let code = 0;\n    code\n}")], "built only main"),
            (&[Swap("main.rs", "    report();\n", "    report();\n    report();\n")], "built only main"),
            (&[Swap("main.rs", "x * 2", "x * 3")], "built only twice"),
            (&[Swap("main.rs", "1 + down(n - 1)", "2 + down(n - 1)")], "built only down"),
            (&[Swap("main.rs", "n / 2", "n / 3")], "built only half"),
            (&[Swap("main.rs", "named(n - 1)", "named(n - 2)")], "built only named"),
            (&[Swap("main.rs", "60+1", "60+2")], "built only table"),
            // What would be said is allowed there.
            (&[Swap("main.rs", "(n + 10)", "(n + 11)")], "built only parens"),
            (&[Swap("main.rs", "strict::safe(1)", "strict::safe(2)")], "built only report"),
            // It is not allowed here.
            (&[Swap("main.rs", "n + 20", "n + 21")], "built only strict::strict"),
            (&[Swap("main.rs", "n + 21", "(n + 21)")], "failed"),
            (&[Swap("main.rs", "(n + 21)", "let N = n; N + 21")], "built all"),
            (&[Swap("main.rs", "let N = n; N + 21", "n + 22")], "built all"),
            (&[Swap("main.rs", "n + 30", "n + 31")], "built only strict::safe"),
            (&[Swap("main.rs", "n + 31", "unsafe { n + 31 }")], "failed"),
            (&[Swap("main.rs", "unsafe { n + 31 }", "n + 32")], "built all"),
            // Only one of these two is there.
            (&[Swap("main.rs", "{ 40 }", "{ 41 }")], "built only system"),
            (&[Swap("main.rs", "{ 50 }", "{ 51 }")], "built all"),
            // The same inside of a body.
            (
                &[Swap(
                    "main.rs",
                    "{ 41 }",
                    "{ #[cfg(target_os = \"linux\")] { 42 } #[cfg(not(target_os = \"linux\"))] { 43 } }",
                )],
                "built only system",
            ),
            (&[Swap("main.rs", "{ 42 }", "{ 44 }")], "built only system"),
            (&[Swap("main.rs", "{ 43 }", "{ 45 }")], "built only system"),
            (&[Swap("main.rs", "n + 22", "#[allow(non_snake_case)] let N = n; N + 22")], "built only strict::strict"),
            (
                &[Swap(
                    "main.rs",
                    "#[allow(non_snake_case)] let N = n; N + 22",
                    "/// Nobody can read this.\n let m = n; m + 22",
                )],
                "built all",
            ),
            (&[Swap("main.rs", "/// Nobody can read this.\n let m = n; m + 22", "n + 23")], "built all"),
            // Whether all that was expected is found again is only known for the whole crate.
            (&[Swap("main.rs", "(70)", "(71)")], "built all"),
            // What stands there only under a condition.
            (&[Swap("main.rs", "{ 80 }", "{ 81 }")], "built only conditional"),
            (
                &[Swap("main.rs", "{ 81 }", "{ #[cfg_attr(all(), allow(unused_parens))] let x = (82); x }")],
                "built only conditional",
            ),
            (&[Swap("main.rs", "allow(unused_parens))] let", "expect(unused_parens))] let")], "built all"),
            (&[Swap("main.rs", "(82)", "(83)")], "built all"),
            // The attribute itself.
            (&[Swap("main.rs", "#[inline]\n", "#[inline(always)]\n")], "built all"),
            (&[Swap("main.rs", "x * 3", "if x > 9 { twice(x - 9) * x + 7 } else { x * 4 }")], "built only twice"),
        ],
    );
}

const WITH_MACROS: &str = "#![no_std]
#![no_main]

macro_rules! number {
    () => { 1 };
    ($first:expr $(, $more:expr)*) => { $first + number!($($more),*) };
}

fn early() -> i32 {
    number!(2, 3)
}

macro_rules! number {
    ($($all:tt)*) => { 100 };
}

#[macro_use]
mod helpers {
    macro_rules! swap {
        ($a:ident, $b:ident) => {
            let c = $a;
            $a = $b;
            $b = c;
        };
    }

    macro_rules! once {
        ($x:expr) => { $x };
    }

    macro_rules! place {
        () => { line!() as i32 };
    }

    macro_rules! inside {
        ($x:expr) => {{ fn helper() -> i32 { $x } helper() }};
    }

    pub mod named {
        macro_rules! double {
            ($x:expr) => { 2 * $x };
        }
        pub(crate) use double;
    }
}

mod shapes;
mod shared;

use helpers::named::double;
use shared::show;

fn late() -> i32 {
    number!(2, 3)
}

fn swapped(mut a: i32, mut b: i32) -> i32 {
    let c = 1000;
    swap!(a, b);
    c + 10 * a + b
}

fn doubled(x: i32) -> i32 {
    double!(x) + 1
}

fn doubled_too(x: i32) -> i32 {
    crate::helpers::named::double!(x) + 2
}

fn only_one(x: i32) -> i32 {
    once!(x) + 3
}

fn told() -> i32 {
    place!() + 4
}

fn hidden() -> i32 {
    inside!(5) + 5
}

fn known() -> i32 {
    if cfg!(target_os = \"linux\") { 6 } else { 7 }
}

fn selected(x: i32) -> i32 {
    cfg_select! {
        target_os = \"linux\" => { x + 8 }
        _ => { x + 9 }
    }
}

fn report() {
    show((early() + late() + swapped(1, 2)) as i64);
    show((doubled(1) + doubled_too(1) + only_one(1)) as i64);
    show((told() + hidden() + known() + selected(1)) as i64);
    show((shapes::area(3, 4) + shapes::edge(3)) as i64);
}

#[unsafe(no_mangle)]
extern \"C\" fn main() -> i32 {
    report();
    shared::line();
    0
}
";

/// A function that calls macros is built alone as well: it sees the macros that the first version saw, and all that
/// counts is what they have made of it.
#[test]
fn a_function_may_call_macros() {
    follow(
        "stays-macros",
        &[],
        WITH_MACROS,
        &[
            // Two macros of the same name, and the place decides which one it is.
            (
                &[Swap("main.rs", "early() -> i32 {\n    number!(2, 3)", "early() -> i32 {\n    number!(2, 3, 4)")],
                "built only early",
            ),
            (
                &[Swap("main.rs", "late() -> i32 {\n    number!(2, 3)", "late() -> i32 {\n    number!(2, 3, 4)")],
                "built only late",
            ),
            // The variable in the macro is not the one around it.
            (&[Swap("main.rs", "c + 10 * a + b", "c + 20 * a + b")], "built only swapped"),
            (&[Swap("main.rs", "swap!(a, b);", "swap!(a, b); swap!(b, a); swap!(a, b);")], "built only swapped"),
            // More lines in front of a place that tells which line it is on.
            (&[Swap("main.rs", "swap!(b, a); swap!(a, b);", "swap!(b, a);\n    swap!(a, b);")], "built all"),
            // One that comes from an import, and one that is called by its path.
            (&[Swap("main.rs", "double!(x) + 1", "double!(x + 1) + 1")], "built only doubled"),
            (&[Swap("main.rs", "double!(x) + 2", "double!(double!(x)) + 2")], "built only doubled_too"),
            (&[Swap("main.rs", "crate::helpers::named::double!(double!(x)) + 2", "x + 2")], "built only doubled_too"),
            // Nobody uses the import any more, and then nobody uses the macro.
            (&[Swap("main.rs", "double!(x + 1) + 1", "helpers::named::double!(x) + 1")], "built all"),
            (&[Swap("main.rs", "use helpers::named::double;\n", "")], "built all"),
            (&[Swap("main.rs", "double!(x) + 1", "double!(x) + 2")], "built only doubled"),
            (&[Swap("main.rs", "helpers::named::double!(x) + 2", "x + 1")], "built all"),
            (&[Swap("main.rs", "    x + 1\n", "    helpers::named::double!(x) + 1\n")], "built all"),
            (&[Swap("main.rs", "once!(x) + 3", "x + 3")], "built all"),
            (&[Swap("main.rs", "x + 3", "once!(x) + 4")], "built all"),
            (&[Swap("main.rs", "    x + 2\n", "    once!(x) + 2\n")], "built only doubled_too"),
            (&[Swap("main.rs", "once!(x) + 4", "x + 4")], "built only only_one"),
            // What the program tells about the place where something stands is never right in a text of its own.
            (&[Swap("main.rs", "place!() + 4", "place!() + 5")], "built all"),
            (&[Swap("main.rs", "{ 6 } else { 7 }", "{ line!() as i32 } else { 7 }")], "built all"),
            (&[Swap("main.rs", "{ line!() as i32 } else { 7 }", "{ 8 } else { 7 }")], "built all"),
            // A definition that only shows once the macro has been expanded.
            (&[Swap("main.rs", "inside!(5) + 5", "inside!(5) + 6")], "built all"),
            (&[Swap("main.rs", "inside!(5) + 6", "7")], "built all"),
            (&[Swap("main.rs", "    7\n", "    inside!(once!(8))\n")], "built all"),
            // Those that the compiler brings along.
            (&[Swap("main.rs", "{ 8 } else { 7 }", "{ 9 } else { 7 }")], "built only known"),
            (&[Swap("main.rs", "cfg!(target_os = \"linux\")", "cfg!(not(target_os = \"linux\"))")], "built only known"),
            (&[Swap("main.rs", "{ x + 8 }", "{ x + 10 }")], "built only selected"),
            (&[Swap("main.rs", "{ x + 9 }", "{ x + nothing }")], "built only selected"),
            // Mistakes, and a macro of the library that needs more than there is.
            (&[Swap("main.rs", "{ x + 10 }", "{ once!() }")], "failed"),
            (&[Swap("main.rs", "{ once!() }", "{ selected!(x) }")], "failed"),
            (&[Swap("main.rs", "{ selected!(x) }", "{ compile_error!(\"no\") }")], "failed"),
            (&[Swap("main.rs", "{ compile_error!(\"no\") }", "{ matches!(x, 1) as i32 }")], "failed"),
            (&[Swap("main.rs", "{ matches!(x, 1) as i32 }", "{ once!(x) }")], "built all"),
            // One that comes too late for this function, and one of its own that hides the one outside.
            (&[Swap("main.rs", "number!(2, 3, 4)\n}\n\nmacro_rules", "once!(2)\n}\n\nmacro_rules")], "failed"),
            (&[Swap("main.rs", "once!(2)\n}\n\nmacro_rules", "number!(2)\n}\n\nmacro_rules")], "built all"),
            (
                &[Swap(
                    "main.rs",
                    "    number!(2)\n",
                    "    macro_rules! number { ($x:expr) => { $x } }\n    number!(2)\n",
                )],
                "built all",
            ),
        ],
    );
}

const EXPECTING: &str = "#![no_std]
#![no_main]

mod shapes;
mod shared;

use shapes::area;
use shared::show;

#[expect(non_snake_case)]
fn Twice(x: i32) -> i32 {
    x * 2
}

fn sum(to: i32) -> i32 {
    let mut sum = 0;
    let mut at = 0;
    while at < to {
        sum += Twice(at);
        at += 1;
    }
    sum
}

#[expect(unused_parens)]
mod inner {
    pub fn last(n: u32) -> u32 {
        (n) % (10)
    }

    pub mod deeper {
        pub fn half(n: i32) -> i32 { (n / 2) }
    }
}

mod outer {
    pub fn edge(n: i32) -> i32 { n * 4 }

    #[expect(unused_parens)]
    pub fn expects() -> i32 { (8) }
}

fn report() {
    show(sum(10) as i64);
    show(area(3, 4) as i64);
    show(shapes::edge(3) as i64);
    show(inner::last(127) as i64);
    show(inner::deeper::half(9) as i64);
    show(outer::edge(9) as i64);
    show(outer::expects() as i64);
}

#[unsafe(no_mangle)]
extern \"C\" fn main() -> i32 {
    report();
    shared::line();
    0
}
";

/// A lint that is expected has to be found again with every build, or it has to be said that it was not.
#[test]
fn what_is_expected_of_other_functions_makes_no_build_bigger() {
    follow(
        "stays-expecting",
        &[],
        EXPECTING,
        &[
            (&[], "built nothing"),
            (&[Swap("main.rs", "n * 4", "n * 4 + 1")], "built only outer::edge"),
            (&[Swap("main.rs", "sum += Twice(at);", "sum += Twice(at) + area(at, 2);")], "built only sum"),
            // What the function itself is expected to do, or the module around it.
            (&[Swap("main.rs", "x * 2", "x * 3")], "built all"),
            (&[Swap("main.rs", "{ (8) }", "{ (9) }")], "built all"),
            (&[Swap("main.rs", "{ (9) }", "{ 9 }")], "built all"),
            (&[Swap("main.rs", "{ 9 }", "{ (9) }")], "built all"),
            (&[Swap("main.rs", "(n / 2)", "(n / 3)")], "built all"),
            (&[Swap("main.rs", "(n / 3)", "n / 3")], "built all"),
            (&[Swap("main.rs", "(n) % (10)", "n % 10")], "built all"),
            (&[Swap("main.rs", "n / 3", "(n / 3)")], "built all"),
            (&[Swap("main.rs", "n * 4 + 1", "n * 4")], "built only outer::edge"),
            // Something that is expected not to be used.
            (
                &[Swap(
                    "main.rs",
                    "fn report()",
                    "#[expect(dead_code)]\nfn unused() -> i32 {\n    1\n}\n\nfn report()",
                )],
                "built all",
            ),
            (&[Swap("main.rs", "n * 4", "n * 5")], "built only outer::edge"),
            (&[Swap("main.rs", " + area(at, 2)", " * 2")], "built only sum"),
            (&[Swap("main.rs", "n * 5", "n * 5 + super::unused()")], "built all"),
            (&[], "built all"),
            (&[Swap("main.rs", " + super::unused()", "")], "built all"),
            (&[Swap("main.rs", "n * 5", "n * 6")], "built only outer::edge"),
            (&[Swap("main.rs", "    1\n", "    2\n")], "built all"),
            // An import that is expected not to be used, or that merely may be there without being used.
            (
                &[Swap(
                    "main.rs",
                    "use shapes::area;",
                    "#[expect(unused_imports)]\nuse shapes::edge;\nuse shapes::area;",
                )],
                "built all",
            ),
            (&[Swap("main.rs", "sum += Twice(at) * 2;", "sum += Twice(at) * 3;")], "built only sum"),
            (&[Swap("main.rs", "sum += Twice(at) * 3;", "sum += Twice(at) * edge(3);")], "built all"),
            (&[Swap("main.rs", "#[expect(unused_imports)]", "#[allow(unused_imports)]")], "built all"),
            (&[Swap("main.rs", "sum += Twice(at) * edge(3);", "sum += Twice(at);")], "built all"),
            (&[Swap("main.rs", "sum += Twice(at);", "sum += Twice(at) + 1;")], "built only sum"),
            // The whole crate.
            (&[Swap("main.rs", "#![no_main]", "#![no_main]\n#![expect(unused_parens)]")], "built all"),
            (&[Swap("main.rs", "n * 6", "(n * 6)")], "built all"),
            (&[Swap("main.rs", "(n * 6)", "n * 6")], "built all"),
        ],
    );
}

/// Each build has another body for one function of a program that is full of all kinds of code.
#[test]
fn random_functions_change_one_at_a_time() {
    const FUNCTIONS: usize = 12;
    const VERSIONS: usize = 4;
    const BUILDS: usize = 12;
    let folder = Folder::new("stays-random");
    let mut random = Random::default();
    let programs_and_choices: Vec<(PathBuf, Vec<(String, usize)>)> = (0..40)
        .map(|at| {
            let versions = Versions::new(&mut random, FUNCTIONS, VERSIONS);
            let mut chosen = [0; FUNCTIONS];
            let builds = (0..=BUILDS).map(|_| {
                let function = random.below(FUNCTIONS as u64) as usize;
                chosen[function] = (chosen[function] + 1 + random.below(VERSIONS as u64 - 1) as usize) % VERSIONS;
                (versions.source(&chosen).replace("#[inline(never)]\n", ""), function)
            });
            (folder.file(&format!("program{at}")), builds.collect())
        })
        .collect();
    for_each(&programs_and_choices, |(path, builds)| {
        let path = folder_with(&programs().join("shared"), path.clone());
        fs::write(path.join("main.rs"), &builds[0].0).unwrap();
        let mut staying = Staying::start(&path);
        staying.compare()?;
        for (at, (text, function)) in builds.iter().enumerate().skip(1) {
            fs::write(path.join("main.rs"), text).unwrap();
            staying.ask();
            let said = staying.compare().map_err(|problem| format!("build {at}: {problem}"))?;
            if said != format!("built only function{function}") {
                return Err(format!("build {at}: it said {said:?} after a change to function{function}"));
            }
        }
        if staying.end() { Ok(()) } else { Err("it does not end well".into()) }
    });
}

/// In each program that lies here as a file, every function does something more in turn.
#[test]
fn all_functions_of_our_programs_change_in_turn() {
    let folder = Folder::new("stays-programs");
    let own = root().join("benchmarks/own");
    let all: Vec<PathBuf> = [sources(&programs()), sources(&own)].concat();
    assert!(all.len() > 60);
    let (builds, small) = (AtomicUsize::new(0), AtomicUsize::new(0));
    for_each(&all, |source| {
        let name = source.file_stem().unwrap().to_str().unwrap();
        let path = folder_with(&source.with_file_name("shared"), folder.file(name));
        let text = fs::read_to_string(source).unwrap();
        fs::write(path.join("main.rs"), &text).unwrap();
        let mut staying = Staying::start(&path);
        staying.compare()?;
        let mut lines: Vec<&str> = text.split_inclusive('\n').collect();
        let begins_function = |line: &str| {
            let line = line.trim();
            (line.starts_with("fn ") || line.starts_with("pub fn ")) && line.ends_with('{')
        };
        let functions: Vec<usize> = (0..lines.len()).filter(|at| begins_function(lines[*at])).collect();
        // From the end, so that the others stay where they are.
        for at in functions.into_iter().rev() {
            lines.insert(at + 1, "    crate::shared::put(46);\n");
            fs::write(path.join("main.rs"), lines.concat()).unwrap();
            staying.ask();
            let said = staying.compare().map_err(|problem| format!("line {}: {problem}", at + 1))?;
            builds.fetch_add(1, Ordering::Relaxed);
            if said.starts_with("built only ") {
                small.fetch_add(1, Ordering::Relaxed);
            }
        }
        staying.end();
        Ok(())
    });
    let (builds, small) = (builds.into_inner(), small.into_inner());
    assert!(small * 2 > builds, "only {small} of {builds} builds were small");
}

/// It holds what is known about every version of a function, until all of the crate is built again.
#[test]
fn memory_stays_within_a_bound() {
    const LINES: usize = 2_000;
    const BUILDS: usize = 100;
    let version = |number: usize| {
        let lines = "    x = (x ^ 5) & 1023;\n".repeat(LINES);
        let long = format!("fn long(mut x: i32) -> i32 {{\n    x += {number};\n{lines}    x\n}}\n");
        let main =
            "#[unsafe(no_mangle)]\nextern \"C\" fn main() -> i32 {\n    shared::show(long(1) as i64);\n    0\n}\n";
        format!("#![no_std]\n#![no_main]\n\nmod shared;\n\n{long}\n{main}")
    };
    let folder = Folder::new("stays-memory");
    let path = folder_with(&programs().join("shared"), folder.file("crate"));
    fs::write(path.join("main.rs"), version(0)).unwrap();
    let mut staying = Staying::start(&path);
    assert_eq!(staying.compare().as_deref(), Ok("built all"));
    let (mut whole, mut held) = (0, vec![]);
    for number in 1..=BUILDS {
        fs::write(path.join("main.rs"), version(number)).unwrap();
        staying.ask();
        match staying.compare().unwrap().as_str() {
            "built all" => whole += 1,
            said => assert_eq!(said, "built only long"),
        }
        held.push(staying.holds());
    }
    assert!(staying.end());
    // Together the versions have almost 5 MB of text.
    assert!((4..8).contains(&whole), "all of it was built {whole} times");
    let (first, second) = held.split_at(BUILDS / 2);
    let most = |held: &[usize]| held.iter().copied().max().unwrap();
    assert!(most(second) <= most(first) * 5 / 4, "it grows from build to build: {held:?}");
}

/// What is written about each file then depends on all of its text.
#[test]
fn with_checksums_of_its_files_all_of_a_crate_is_built() {
    let folder = Folder::new("stays-checksums");
    let path = folder_with(&programs().join("shared"), folder.file("crate"));
    fs::write(path.join("main.rs"), MAIN).unwrap();
    fs::write(path.join("shapes.rs"), SHAPES).unwrap();
    let mut staying = Staying::start_with(&["-Z", "checksum-hash-algorithm=blake3"], &path);
    assert_eq!(staying.compare().as_deref(), Ok("built all"));
    fs::write(path.join("main.rs"), MAIN.replace("x * 2", "x * 3")).unwrap();
    staying.ask();
    assert_eq!(staying.compare().as_deref(), Ok("built all"));
    assert!(staying.end());
}

/// If the last build has failed, so has the compiler.
#[test]
fn it_ends_as_the_last_build_did() {
    let folder = Folder::new("stays-end");
    let path = folder_with(&programs().join("shared"), folder.file("crate"));
    fs::write(path.join("main.rs"), MAIN).unwrap();
    let mut staying = Staying::start(&path);
    assert_eq!(staying.compare().as_deref(), Ok("failed"));
    assert!(!staying.end());
}

/// Standard input cannot be two things at once.
#[test]
fn the_program_cannot_come_from_standard_input() {
    let output = ori().args(["--stay", "-"]).stdin(Stdio::null()).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let message = "with `--stay`, standard input is for the next builds and cannot be the program as well";
    assert_eq!(String::from_utf8(output.stderr).unwrap().trim_end(), format!("error: {message}"));
}
