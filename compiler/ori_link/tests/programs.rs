//! Programs of hand-written machine code are made in both ways, by this crate alone and by `cc` from its object files.
//! They have to do the same, and the tables in them have to say the same.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Mutex;

use ori_link::{Functions, Library, Obstacle, Program, Wishes, object, program};

/// Machine code with the places of the functions that it calls.
type Code = (Vec<u8>, Vec<(u32, &'static str)>);

/// Puts machine code together. A name stands for the distance to the function that has it.
macro_rules! code {
    ($($part:tt)*) => {{
        let mut code: Code = (vec![], vec![]);
        $(Part::from($part).append(&mut code);)*
        code
    }};
}

enum Part {
    Byte(u8),
    To(&'static str),
}

impl From<u8> for Part {
    fn from(byte: u8) -> Self {
        Part::Byte(byte)
    }
}

impl From<&'static str> for Part {
    fn from(name: &'static str) -> Self {
        Part::To(name)
    }
}

impl Part {
    fn append(self, (bytes, calls): &mut Code) {
        match self {
            Part::Byte(byte) => bytes.push(byte),
            Part::To(name) => {
                calls.push((bytes.len() as u32, name));
                bytes.extend_from_slice(&[0; 4]);
            }
        }
    }
}

/// Prints `ok` and returns what the function `own` gives.
fn prints_ok() -> Code {
    code![
        0x53 // push rbx, to align the stack
        0xbf b'o' 0 0 0 0xe8 "putchar" // mov edi, 'o'; call putchar
        0xbf b'k' 0 0 0 0xe8 "putchar"
        0xbf b'\n' 0 0 0 0xe8 "putchar"
        0xe8 "own"
        0x5b 0xc3 // pop rbx; ret
    ]
}

/// Returns this number.
fn gives(number: u8) -> Code {
    code![0xb8 number 0 0 0 0xc3]
}

/// Prints the value of the environment variable that the first argument names, and returns how many arguments there are.
fn prints_variable() -> Code {
    code![
        0x53 0x89 0xfb // push rbx; mov ebx, edi
        0x48 0x8b 0x7e 0x08 // mov rdi, [rsi + 8]
        0xe8 "getenv"
        0x48 0x89 0xc7 // mov rdi, rax
        0xe8 "puts"
        0x89 0xd8 0x5b 0xc3 // mov eax, ebx; pop rbx; ret
    ]
}

/// Calls these functions without arguments, one after another, and returns what the last one gives.
fn calls(names: &[&'static str]) -> Code {
    let mut code = code![0x53];
    for name in names {
        Part::Byte(0xe8).append(&mut code);
        Part::To(name).append(&mut code);
    }
    Part::Byte(0x5b).append(&mut code);
    Part::Byte(0xc3).append(&mut code);
    code
}

/// The functions by name, and whether others can see them.
type Crate = [(&'static str, bool, Code)];

fn functions(all: &Crate) -> Functions {
    let mut functions = Functions::default();
    for (name, exported, (bytes, calls)) in all {
        functions.add(name, *exported, bytes, calls.iter().copied());
    }
    functions
}

/// The contents of a library of the system, found as `cc` finds it.
fn library(name: &str) -> Vec<u8> {
    let found = output_of(Command::new("cc").arg(format!("-print-file-name={name}")));
    let path = PathBuf::from(String::from_utf8(found.stdout).unwrap().trim_end());
    assert!(path.is_absolute(), "cc knows no {name}");
    fs::read(path).unwrap()
}

/// A folder for the files of one test.
fn folder(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// A process that starts inherits every file that is open at that moment, and the system runs no program that somebody
/// could still write to. So programs are written and processes are started one at a time.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn output_of(command: &mut Command) -> Output {
    let start = ONE_AT_A_TIME.lock().unwrap();
    let child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    drop(start);
    child.wait_with_output().unwrap()
}

/// Writes a program and runs it.
fn run(file: &Path, program: &[u8], arguments: &[&str]) -> Output {
    let writing = ONE_AT_A_TIME.lock().unwrap();
    fs::write(file, program).unwrap();
    fs::set_permissions(file, Permissions::from_mode(0o755)).unwrap();
    drop(writing);
    output_of(Command::new(file).args(arguments).env("WORD", "a word"))
}

/// What `cc` makes of the object file.
fn with_cc(folder: &Path, functions: &Functions, libraries: &[&str]) -> Vec<u8> {
    let (input, output) = (folder.join("input.o"), folder.join("with-cc"));
    fs::write(&input, object(functions, "main", false)).unwrap();
    let made = output_of(
        Command::new("cc").args(["-pie", "-Wl,-z,relro,-z,now"]).arg(&input).arg("-o").arg(&output).args(libraries),
    );
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    fs::read(output).unwrap()
}

fn readelf(arguments: &[&str], file: &Path) -> String {
    let answer = output_of(Command::new("readelf").env("LC_ALL", "C").args(arguments).arg("-W").arg(file));
    let text = String::from_utf8(answer.stdout).unwrap();
    assert!(answer.status.success() && answer.stderr.is_empty(), "{}{text}", String::from_utf8_lossy(&answer.stderr));
    assert!(!text.contains("arning") && !text.contains("corrupt"), "{text}");
    text
}

/// The names with their versions that a program wants from libraries.
fn imports(file: &Path) -> Vec<String> {
    let table = readelf(&["--dyn-syms"], file);
    let mut names: Vec<String> = table
        .lines()
        .filter(|line| line.contains(" UND "))
        .filter_map(|line| Some(line.split_whitespace().nth(7)?.to_owned()))
        .collect();
    names.sort();
    names
}

/// The libraries that a program wants.
fn needs(file: &Path) -> Vec<String> {
    let table = readelf(&["--dynamic"], file);
    let needed = table.lines().filter(|line| line.contains("(NEEDED)"));
    needed.map(|line| line.rsplit_once('[').unwrap().1.trim_end_matches(']').to_owned()).collect()
}

/// To leave the names of all functions in the program.
const NAMED: Wishes = Wishes { names: true, changes: false };

/// Makes the program in both ways and compares what they do. Gives the output of one, and the files of both.
fn both(test: &str, all: &Crate, libraries: &[&str], arguments: &[&str]) -> (Output, PathBuf, PathBuf) {
    let folder = folder(test);
    let functions = functions(all);
    let files: Vec<Vec<u8>> = libraries.iter().chain(&["libc.so.6"]).map(|name| library(name)).collect();
    let read: Vec<Library> = files.iter().map(|file| Library::read(file).unwrap()).collect();
    let own = program(&functions, "main", &read, NAMED).unwrap();
    let names: Vec<String> = libraries.iter().map(|name| format!("-l:{name}")).collect();
    let other = with_cc(&folder, &functions, &names.iter().map(String::as_str).collect::<Vec<&str>>());
    let (own_file, other_file) = (folder.join("own"), folder.join("other"));
    let (own, other) = (run(&own_file, own.bytes(), arguments), run(&other_file, &other, arguments));
    assert_eq!(own, other);
    (own, own_file, other_file)
}

#[test]
fn a_program_does_what_it_does_with_another_linker() {
    let all = [("own", false, gives(7)), ("main", true, prints_ok())];
    let (output, own, other) = both("does", &all, &[], &[]);
    assert_eq!((output.stdout.as_slice(), output.status.code()), (&b"ok\n"[..], Some(7)));
    assert_eq!(needs(&own), ["libc.so.6"]);
    let theirs = imports(&other);
    let ours = imports(&own);
    assert_eq!(ours.len(), 2);
    assert!(ours.iter().all(|name| theirs.contains(name)), "{ours:?} {theirs:?}");
}

#[test]
fn a_program_gets_its_arguments_and_its_environment() {
    let (output, ..) = both("arguments", &[("main", true, prints_variable())], &[], &["WORD", "more", "of them"]);
    assert_eq!((output.stdout.as_slice(), output.status.code()), (&b"a word\n"[..], Some(4)));
}

#[test]
fn functions_come_from_the_library_that_has_them() {
    let all = [("main", true, calls(&["getpid", "fegetround"]))];
    let (output, own, _) = both("libraries", &all, &["libm.so.6"], &[]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(needs(&own), ["libm.so.6", "libc.so.6"]);
    // One that nothing is taken from is not asked for.
    let (_, own, _) = both("libraries", &[("main", true, gives(1))], &["libm.so.6"], &[]);
    assert_eq!(needs(&own), ["libc.so.6"]);
}

#[test]
fn a_program_asks_for_the_newest_version_as_another_linker_does() {
    // There are two of this one, and the older one is only for programs that were made long ago.
    let mut code = code![0x53 0x31 0xd2 0x48 0x89 0xf7]; // push rbx; xor edx, edx; mov rdi, rsi
    for part in [Part::Byte(0xe8), Part::To("memcpy"), Part::Byte(0x31), Part::Byte(0xc0)] {
        part.append(&mut code); // call memcpy; xor eax, eax
    }
    code.0.extend([0x5b, 0xc3]); // pop rbx; ret
    let (output, own, other) = both("versions", &[("main", true, code)], &[], &[]);
    assert_eq!(output.status.code(), Some(0));
    let copies = |file: &Path| imports(file).into_iter().filter(|name| name.starts_with("memcpy")).collect::<Vec<_>>();
    assert_eq!(copies(&own), ["memcpy@GLIBC_2.14"]);
    assert_eq!(copies(&own), copies(&other));
}

#[test]
fn other_tools_understand_the_file() {
    let all = [
        ("own", false, gives(7)),
        ("others_can_see_this", true, gives(8)),
        ("main", true, calls(&["getpid", "others_can_see_this", "own"])),
        ("nobody_calls_this", false, calls(&["there_is_no_such_function"])),
    ];
    let folder = folder("tools");
    let libc = library("libc.so.6");
    let functions = functions(&all);
    let libraries = [Library::read(&libc).unwrap()];
    let file = folder.join("with-names");
    let with_names = program(&functions, "main", &libraries, NAMED).unwrap();
    assert_eq!(run(&file, with_names.bytes(), &[]).status.code(), Some(7));
    let tables = readelf(&["--all"], &file);
    for function in ["own", "others_can_see_this", "main", "_start", "getpid@GLIBC_2.2.5"] {
        assert!(tables.lines().any(|line| line.ends_with(&format!(" {function}"))), "{function} is not in {tables}");
    }
    assert!(!tables.contains("there_is_no_such_function") && !tables.contains("nobody_calls_this"), "{tables}");

    let without_names = program(&functions, "main", &libraries, Wishes::default()).unwrap();
    let file = folder.join("without-names");
    assert_eq!(run(&file, without_names.bytes(), &[]).status.code(), Some(7));
    assert!(!readelf(&["--all"], &file).contains("others_can_see_this"));
    assert!(without_names.bytes().len() < with_names.bytes().len());

    // This tool takes the names out, and writes everything else anew.
    let stripped = folder.join("stripped");
    let made = output_of(Command::new("strip").arg("-o").arg(&stripped).arg(folder.join("with-names")));
    assert!(made.status.success() && made.stderr.is_empty(), "{}", String::from_utf8_lossy(&made.stderr));
    assert_eq!(output_of(&mut Command::new(&stripped)).status.code(), Some(7));
    readelf(&["--all"], &stripped);
}

#[test]
fn nothing_can_be_written_and_run() {
    let all = [("own", false, gives(7)), ("main", true, prints_ok())];
    let (_, own, other) = both("rights", &all, &[], &[]);
    for file in [own, other] {
        let segments = readelf(&["--segments"], &file);
        let rights = |kind: &str| -> Vec<String> {
            let of_kind = segments.lines().filter(|line| line.trim_start().starts_with(kind));
            // Between the sizes and the alignment.
            of_kind
                .map(|line| line.split_whitespace().skip(6).filter(|word| !word.starts_with("0x")).collect())
                .collect()
        };
        assert!(rights("LOAD").iter().all(|rights| rights != "RWE" && rights != "WE"), "{segments}");
        assert_eq!(rights("GNU_STACK"), ["RW"]);
        assert_eq!(rights("GNU_RELRO"), ["R"]);
        assert!(readelf(&["--dynamic"], &file).contains("PIE"));
    }
    // After the loader has filled in everything, nothing that it has filled in can be changed.
    let folder = folder("rights");
    let sections = readelf(&["--segments"], &folder.join("own"));
    let protected = sections.lines().rfind(|line| line.trim_start().starts_with("08 ")).unwrap();
    assert_eq!(protected.split_whitespace().skip(1).collect::<Vec<_>>(), [".dynamic", ".got", ".relro_padding"]);
}

#[test]
fn a_program_is_the_same_whenever_it_is_made() {
    let libc = library("libc.so.6");
    let libraries = [Library::read(&libc).unwrap()];
    let make = |number: u8| {
        let all = [("main", true, gives(number))];
        program(&functions(&all), "main", &libraries, NAMED).unwrap().bytes().to_vec()
    };
    assert_eq!(make(1), make(1));
    // Not only the code tells programs apart, their identity does so too.
    let differences = make(1).iter().zip(make(2)).filter(|(one, other)| **one != *other).count();
    assert!(differences > 10, "{differences}");
}

/// What stands in the way of making a program.
fn obstacle(all: &Crate, libraries: &[Library]) -> Option<Obstacle> {
    program(&functions(all), "main", libraries, NAMED).err()
}

#[test]
fn another_linker_is_needed_where_names_are_not_clear() {
    let libc = library("libc.so.6");
    let libraries = [Library::read(&libc).unwrap()];
    let main = |names: &[&'static str]| ("main", true, calls(names));
    let missing = |name: &str| Some(Obstacle::Missing(name.to_string()));
    let calls_nobody = [main(&["there_is_no_such_function"])];
    assert_eq!(obstacle(&calls_nobody, &libraries), missing("there_is_no_such_function"));
    // This is a variable.
    assert_eq!(obstacle(&[main(&["stdout"])], &libraries), missing("stdout"));
    assert_eq!(obstacle(&[("other", true, gives(1))], &libraries), missing("main"));
    // The library has the first of these too, whether the program calls it or not. It would call the second one. The
    // others are defined or called by what other linkers add to a program, or may be.
    for name in
        ["malloc", "__tls_get_addr", "_start", "_fini", "__gmon_start__", "_ITM_registerTMCloneTable", "__other"]
    {
        let shared = Some(Obstacle::Shared(name.to_string()));
        assert_eq!(obstacle(&[main(&[]), (name, true, gives(1))], &libraries), shared);
    }
    // What others cannot see does no harm, nor does a name that a compiler has made up.
    assert_eq!(obstacle(&[main(&["malloc"]), ("malloc", false, gives(1))], &libraries), None);
    for name in ["_RNvCsgi4QkCu39u7_7___rustc17rust_begin_unwind", "_ZN4main5panic17h0123456789abcdefE"] {
        assert_eq!(obstacle(&[main(&[]), (name, true, gives(1))], &libraries), None);
    }
}

#[test]
fn a_damaged_library_is_refused_or_read_but_never_more() {
    let whole = library("libc.so.6");
    let functions_of = [("main", true, calls(&["getpid", "malloc", "there_is_no_such_function"]))];
    let functions = functions(&functions_of);
    for part in 0..200 {
        let file = &whole[..whole.len() * part / 200];
        if let Some(library) = Library::read(file) {
            assert!(program(&functions, "main", &[library], NAMED).is_err());
        }
    }
    // The tables that everything else is found by lie in the first and the last pages.
    for at in (0..4096).chain(whole.len() - 4096..whole.len()) {
        let mut damaged = whole.clone();
        damaged[at] ^= 0xff;
        if let Some(library) = Library::read(&damaged) {
            #[expect(clippy::let_underscore_must_use, reason = "either answer is right, as long as there is one")]
            let _ = program(&functions, "main", &[library], NAMED);
        }
    }
}

/// A function that prints letters and then calls others.
struct Speaker {
    letters: String,
    calls: Vec<&'static str>,
    /// How many of its bytes do nothing.
    idle: usize,
}

impl Speaker {
    fn random(own: usize, mut below: impl FnMut(usize) -> usize) -> Speaker {
        let letters = (0..below(4)).map(|_| char::from(b'a' + below(26) as u8)).collect();
        // Only those that come after it, so that every program ends.
        let others = &SPEAKERS[own + 1..];
        let mut calls: Vec<&str> =
            (0..below(3)).filter(|_| !others.is_empty()).map(|_| others[below(others.len())]).collect();
        if below(40) == 0 {
            calls.push(["getpid", "getppid", "getuid", "geteuid"][below(4)]);
        }
        Speaker { letters, calls, idle: if below(3) == 0 { below(6000) } else { below(40) } }
    }

    fn code(&self) -> Code {
        let mut code = code![0x53]; // push rbx
        for letter in self.letters.bytes() {
            for part in [0xbf, letter, 0, 0, 0, 0xe8] {
                Part::Byte(part).append(&mut code); // mov edi, letter; call putchar
            }
            Part::To("putchar").append(&mut code);
        }
        for name in &self.calls {
            Part::Byte(0xe8).append(&mut code);
            Part::To(name).append(&mut code);
        }
        code.0.extend(std::iter::repeat_n(0x90, self.idle));
        code.0.extend([0x31, 0xc0, 0x5b, 0xc3]); // xor eax, eax; pop rbx; ret
        code
    }
}

const SPEAKERS: [&str; 9] = ["main", "a", "b", "c", "d", "e", "f", "g", "h"];

/// What a function prints together with all that it calls.
fn said(by: &str, all: &[Speaker]) -> String {
    let Some(speaker) = SPEAKERS.iter().position(|name| *name == by).map(|at| &all[at]) else { return String::new() };
    let others = speaker.calls.iter().map(|name| said(name, all));
    speaker.letters.clone() + &others.collect::<String>()
}

/// Whether the table of names leads to the code that each function has now, except for the distances in it. Gives how
/// many functions are in the program, and the mark that tells it apart.
fn check_names(program: &[u8], codes: &[&Code]) -> (usize, Vec<u8>) {
    use object::{Object, ObjectSection, ObjectSymbol};
    let file = object::File::parse(program).unwrap();
    let text = file.section_by_name(".text").unwrap();
    let (begin, bytes) = (text.address(), text.data().unwrap());
    let mut found = 0;
    for (name, (expected, calls)) in SPEAKERS.iter().zip(codes) {
        let Some(symbol) = file.symbols().find(|symbol| symbol.name() == Ok(name)) else { continue };
        let mut code = bytes[(symbol.address() - begin) as usize..][..symbol.size() as usize].to_vec();
        calls.iter().for_each(|(at, _)| code[*at as usize..][..4].fill(0));
        assert!(code == *expected, "the code of {name} is not where the table says");
        found += 1;
    }
    (found, file.build_id().unwrap().unwrap().to_vec())
}

#[test]
fn single_functions_of_a_program_can_be_replaced() {
    const STEPS: usize = 400;
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut below = |n: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % n as u64) as usize
    };
    let mut speakers: Vec<Speaker> = (0..SPEAKERS.len()).map(|own| Speaker::random(own, &mut below)).collect();
    let first: Vec<Code> = speakers.iter().map(Speaker::code).collect();
    let steps: Vec<(usize, Speaker)> = (0..STEPS)
        .map(|_| below(SPEAKERS.len()))
        .collect::<Vec<usize>>()
        .into_iter()
        .map(|own| (own, Speaker::random(own, &mut below)))
        .collect();
    let codes: Vec<Code> = steps.iter().map(|(_, speaker)| speaker.code()).collect();

    let folder = folder("replaced");
    let libc = library("libc.so.6");
    let libraries = [Library::read(&libc).unwrap()];
    let mut functions = Functions::default();
    for (name, (bytes, calls)) in SPEAKERS.iter().zip(&first) {
        functions.add(name, *name == "main", bytes, calls.iter().copied());
    }
    let wishes = Wishes { names: true, changes: true };
    let make = |functions: &Functions| -> Program { program(functions, "main", &libraries, wishes).unwrap() };
    let mut current: Vec<&Code> = first.iter().collect();
    let mut program = make(&functions);
    let mut made_anew = 0;
    let (mut most, mut mark) = check_names(program.bytes(), &current);
    for ((own, speaker), code) in steps.into_iter().zip(&codes) {
        functions.replace(own, &code.0, code.1.iter().copied());
        (current[own], speakers[own]) = (code, speaker);
        let before = program.bytes().to_vec();
        if !program.replace(&functions, own) {
            assert!(program.bytes() == before, "a program that cannot be changed is left as it is");
            program = make(&functions);
            made_anew += 1;
        }
        let output = run(&folder.join("program"), program.bytes(), &[]);
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(String::from_utf8(output.stdout).unwrap(), said("main", &speakers));
        let (found, new_mark) = check_names(program.bytes(), &current);
        most = most.max(found);
        assert!(program.bytes() == before || new_mark != mark, "two programs have the same mark");
        mark = new_mark;
    }
    assert!(most > SPEAKERS.len() / 2, "never more than {most} functions in the program");
    assert!((5..STEPS / 3).contains(&made_anew), "made anew {made_anew} times");
    readelf(&["--all"], &folder.join("program"));
}
