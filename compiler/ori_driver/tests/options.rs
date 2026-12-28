//! Every option does what it does under rustc or is refused by its name, and command lines are read as rustc reads them.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

mod support;

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use nix::pty::openpty;
use ori_graph::Op;
use support::{Folder, for_each, ori, root, run, rustc, script, text};

/// A value for each option that has to be tried with one. All options are tried on their own as well.
const VALUES: &str = "
    -C code-model=small
    -C code-model=large
    -C codegen-units=4
    -C collapse-macro-debuginfo=yes
    -C debug-assertions=no
    -C debuginfo=2
    -C dlltool=/usr/bin/true
    -C dwarf-version=5
    -C extra-filename=-more
    -C force-frame-pointers=no
    -C force-unwind-tables=no
    -C incremental=results
    -C instrument-coverage=no
    -C link-arg=
    -C link-arg=-Wl,-z,now
    -C link-args=-Wl,-z,now -Wl,-O1
    -C link-self-contained=no
    -C link-self-contained=-linker
    -C linker=
    -C linker=cc
    -C linker-features=-lld
    -C linker-features=+lld
    -C linker-flavor=gnu-cc
    -C linker-plugin-lto=no
    -C llvm-args=--inline-threshold=3
    -C lto=thin
    -C metadata=one
    -C opt-level=3
    -C overflow-checks=no
    -C panic=abort
    -C passes=mem2reg
    -C prefer-dynamic=no
    -C profile-use=/dev/null
    -C relocation-model=static
    -C relro-level=off
    -C remark=all
    -C rpath=no
    -C split-debuginfo=packed
    -C strip=symbols
    -C symbol-mangling-version=legacy
    -C target-cpu=x86-64
    -C target-cpu=haswell
    -C target-feature=+sse3
    -C unsafe-allow-abi-mismatch=retpoline
    -Z allow-features=no_core
    -Z cf-protection=full
    -Z checksum-hash-algorithm=blake3
    -Z codegen-backend=llvm
    -Z crate-attr=allow(unused)
    -Z cross-crate-inline-threshold=100
    -Z debuginfo-compression=zlib
    -Z dump-mir=all
    -Z dwarf-version=5
    -Z fmt-debug=none
    -Z function-return=thunk-extern
    -Z hint-msrv=1.70.0
    -Z ignore-directory-in-diagnostics-source-blocks=/nowhere
    -Z inline-mir-forwarder-threshold=10
    -Z inline-mir-hint-threshold=10
    -Z inline-mir-threshold=10
    -Z large-data-threshold=10
    -Z layout-seed=7
    -Z location-detail=none
    -Z merge-functions=disabled
    -Z min-function-alignment=64
    -Z min-recursion-limit=64
    -Z mir-enable-passes=+GVN
    -Z mir-opt-level=2
    -Z mir-strip-debuginfo=all-locals
    -Z move-size-limit=1
    -Z on-broken-pipe=kill
    -Z panic-in-drop=abort
    -Z patchable-function-entry=4
    -Z pre-link-arg=-Wl,-O1
    -Z pre-link-args=-Wl,-O1 -Wl,-z,now
    -Z proc-macro-execution-strategy=same-thread
    -Z profile-sample-use=/dev/null
    -Z regparm=3
    -Z remap-cwd-prefix=/elsewhere
    -Z sanitizer=address
    -Z self-profile-counter=wall-time
    -Z self-profile-events=default
    -Z simulate-remapped-rust-src-base=/rustc/x
    -Z split-dwarf-kind=single
    -Z split-dwarf-out-dir=debug
    -Z src-hash-algorithm=sha256
    -Z stack-protector=all
    -Z temps-dir=steps
    -Z threads=2
    -Z tls-model=initial-exec
    -Z tune-cpu=x86-64
    -Z unpretty=normal
";

/// With these, only the results are compared: the lists of options are in another order, ori has no debug information and
/// says so, LLVM says that the profile is none, and the last ones show the compiler's own steps and source.
const IN_OTHER_WORDS: [&str; 9] = [
    "-C help",
    "-C debuginfo=2",
    "-C profile-use=/dev/null",
    "-Z help",
    "-Z input-stats",
    "-Z time-passes",
    "-Z track-diagnostics",
    "-Z treat-err-as-bug",
    "-Z unpretty=normal",
];

/// The lines about each option that a compiler has behind a letter.
fn listed(mut compiler: Command, letter: &str) -> Vec<(String, String)> {
    let output = String::from_utf8(compiler.args([letter, "help"]).output().unwrap().stdout).unwrap();
    let lines = output.lines().filter_map(|line| {
        let (name, meaning) = line.trim().strip_prefix(letter)?.split_once("=val -- ")?;
        Some((name.trim().to_owned(), meaning.to_owned()))
    });
    lines.collect()
}

/// What comes of compiling a source with one more option.
#[derive(PartialEq, Debug)]
struct Outcome {
    status: Option<i32>,
    printed: String,
    /// rustc shows what it finds step by step, and ori from the top of the source to its end.
    messages: BTreeSet<String>,
    /// How the program ends, if there is one.
    program: Option<Option<i32>>,
}

fn outcome(mut compiler: Command, option: &str, source: &Path, folder: &Path) -> Outcome {
    std::fs::create_dir_all(folder).unwrap();
    let (letter, given) = option.split_once(' ').unwrap();
    compiler.args(["-Z", "unstable-options", letter, given, "-o", "program"]).arg(source).current_dir(folder);
    let output = compiler.output().unwrap();
    let program = folder.join("program");
    Outcome {
        status: output.status.code(),
        printed: String::from_utf8(output.stdout).unwrap(),
        messages: String::from_utf8(output.stderr).unwrap().split("\n\n").map(String::from).collect(),
        program: program.exists().then(|| run(&program).unwrap().status),
    }
}

#[test]
fn every_option_is_obeyed_or_refused_by_its_name() {
    let sources = ["output/seven.rs", "mistakes/each-step.rs"].map(|name| tests().join(name));
    let mut options: Vec<String> =
        VALUES.lines().map(str::trim).filter(|line| !line.is_empty()).map(Into::into).collect();
    for letter in ["-C", "-Z"] {
        let names = listed(rustc(), letter);
        assert!(names.len() > 40, "rustc lists {names:?}");
        options.extend(names.into_iter().map(|(name, _)| format!("{letter} {name}")));
    }
    let options: Vec<(usize, String)> = options.into_iter().enumerate().collect();
    let folder = Folder::new("options");
    for_each(&options, |(at, option)| {
        let name = option.split('=').next().unwrap();
        for (source, step) in sources.iter().zip(["right", "wrong"]) {
            let place = |compiler: &str| folder.file(&format!("{step}-{at}-{compiler}"));
            let ours = outcome(ori(), option, source, &place("ori"));
            let refusal = |message: &String| {
                let first = message.lines().next().unwrap_or_default();
                first.starts_with(&format!("error: ori does not support `{name}")) && first.ends_with(" yet")
            };
            if ours.messages.iter().any(refusal) {
                if ours.status != Some(1) || ours.program.is_some() {
                    return Err(format!("it is refused, and yet something happens: {ours:#?}"));
                }
                continue;
            }
            let theirs = outcome(rustc(), option, source, &place("rustc"));
            let is_same = match IN_OTHER_WORDS.contains(&option.as_str()) {
                true => (ours.status, &ours.program) == (theirs.status, &theirs.program),
                false => ours == theirs,
            };
            if !is_same {
                return Err(format!("{step} program:\nori: {ours:#?}\nrustc: {theirs:#?}"));
            }
        }
        Ok(())
    });
}

/// The second function computes something that nobody needs.
const NEEDLESS: &str = r#"#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    seven(3, 4)
}

fn seven(a: i32, b: i32) -> i32 {
    let _needless = a ^ b;
    a + b
}
"#;

#[test]
fn functions_go_through_the_passes_that_were_asked_for() {
    let folder = Folder::new("passes");
    let (source, program, graphs) = (folder.file("main.rs"), folder.file("main"), folder.file("main.graph"));
    std::fs::write(&source, NEEDLESS).unwrap();
    let build = |options: &[&str]| {
        let mut compiler = ori();
        compiler.args(options).args(["-C", "save-temps"]).arg("-o").arg(&program).arg(&source);
        compiler.output().unwrap()
    };
    let made = |options: &[&str]| {
        let output = build(options);
        assert!(output.status.success(), "{options:?}: {}", text(&output));
        assert_eq!(run(&program).unwrap().status, Some(7), "{options:?}");
        let file = ori_graph::File::open(&graphs).unwrap();
        let seven = file.view().graph(1);
        let is_needless_there = seven.nodes().any(|node| seven.op(node) == Op::Xor);
        (is_needless_there, std::fs::read(&graphs).unwrap(), std::fs::read(&program).unwrap())
    };
    let usual = made(&[]);
    assert!(!usual.0, "the usual passes leave what nobody needs");
    assert!(made(&["-C", "no-prepopulate-passes"]).0, "something was taken away without a pass");
    assert!(made(&["-C", "no-prepopulate-passes", "-C", "passes=prune"]) == usual);
    assert!(made(&["-C", "passes=prune prune"]) == usual);

    let refused = build(&["-C", "passes=prune fold"]);
    assert_eq!(refused.status.code(), Some(1));
    let said = String::from_utf8(refused.stderr).unwrap();
    let expected = [
        "error: ori does not support `-C passes=fold` yet",
        "  |",
        "  = note: there is no pass `fold`, only `prune`, which removes everything that no result depends on",
        "",
        "error: aborting due to 1 previous error",
        "",
        "",
    ];
    assert_eq!(said, expected.join("\n"));
}

#[test]
fn the_lists_tell_what_happens_to_each_option() {
    let folder = Folder::new("lists-of-options");
    for letter in ["-C", "-Z"] {
        let sorted = |mut options: Vec<(String, String)>| {
            options.sort();
            options
        };
        let mut theirs = sorted(listed(rustc(), letter));
        theirs.retain(|(_, meaning)| !meaning.starts_with("this option has been removed"));
        assert_eq!(sorted(listed(ori(), letter)), theirs);

        let output = String::from_utf8(ori().args([letter, "help"]).output().unwrap().stdout).unwrap();
        let (_, refused) = output.split_once("ori does not support these yet:").unwrap();
        for line in refused.lines().filter_map(|line| line.trim().strip_prefix(letter)) {
            let name = line.split('=').next().unwrap().trim();
            for given in [name.to_owned(), format!("{name}=1")] {
                let mut compiler = ori();
                compiler.args([letter, &given]).arg(seven()).arg("-o").arg(folder.file("program"));
                let output = compiler.output().unwrap();
                assert_eq!(output.status.code(), Some(1), "{letter} {given}: {}", text(&output));
            }
        }
        assert!(!folder.file("program").exists());
    }
}

/// A program that ends with the status 7.
fn seven() -> PathBuf {
    tests().join("output/seven.rs")
}

fn tests() -> PathBuf {
    root().join("compiler/ori_driver/tests")
}

/// Questions about the compiler, and mistakes that need no program. Both compilers are given these and nothing else.
const QUESTIONS: &[&str] = &[
    "",
    "-h",
    "--help -v",
    "-W all",
    "-C help -W all",
    "--explain E0308",
    "--explain 308",
    "--explain e0004",
    "--explain E9999",
    "--explain E99999",
    "--explain nonsense",
    "-C",
    "-o",
    "-O",
    "-Z teach",
    "--nonsense",
    "--threads=3",
    "--opt-level=3",
    "-o one -o two",
    "--print nonsense",
    "--edition 1999",
];

/// Ways to name the program and what is wanted of it. The usual options stand before them.
const LINES: &[&str] = &[
    "-o program seven.rs",
    "-o program -- seven.rs",
    "seven.rs -- -o program",
    "seven.rs seven.rs",
    "missing.rs",
    "folder",
    "@arguments.txt",
    "@missing.txt",
    "@latin.txt",
    "@shell:quoted.txt",
    "-Z shell-argfiles @shell:quoted.txt",
    "-Zshell-argfiles @shell:quoted.txt",
    "-Z shell-argfiles @shell:unfinished.txt",
    "-optimize seven.rs",
    "-o3 seven.rs",
    "--sysroot /nowhere seven.rs",
    "--error-format=json --json=artifacts --emit=obj,link seven.rs",
    "--error-format=json --json=artifacts --emit=dep-info,link -o program seven.rs",
    "--crate-name other --out-dir folder seven.rs",
];

/// Everything that there is to see of a call.
#[derive(PartialEq, Debug)]
struct Call {
    status: Option<i32>,
    printed: String,
    said: String,
    /// The files that are there after it, and how those end that are programs.
    files: Vec<(String, Option<i32>)>,
}

/// Calls a compiler in a folder of its own that holds everything that the lines above name.
fn call(mut compiler: Command, line: &str, input: &[u8], place: &str) -> Call {
    let folder = Folder::new(place);
    std::fs::copy(seven(), folder.file("seven.rs")).unwrap();
    std::fs::create_dir_all(folder.file("folder")).unwrap();
    std::fs::write(folder.file("arguments.txt"), "-o\nprogram\nseven.rs\n").unwrap();
    std::fs::write(folder.file("quoted.txt"), "-o 'a program' \\\n  seven.rs").unwrap();
    std::fs::write(folder.file("unfinished.txt"), "-o 'a program seven.rs").unwrap();
    std::fs::write(folder.file("latin.txt"), b"caf\xe9.rs").unwrap();

    compiler.args(line.split_whitespace()).current_dir(folder.file(""));
    let pipes = compiler.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut running = pipes.spawn().unwrap();
    #[expect(clippy::let_underscore_must_use, reason = "a compiler that does not read its input may be gone already")]
    let _ = running.stdin.take().unwrap().write_all(input);
    let output = running.wait_with_output().unwrap();

    let mut files = vec![];
    for place in ["", "folder"] {
        for entry in std::fs::read_dir(folder.file(place)).unwrap().map(Result::unwrap) {
            let name = Path::new(place).join(entry.file_name()).into_os_string().into_string().unwrap();
            let is_program = entry.metadata().unwrap().is_file() && !name.contains('.');
            files.push((name, if is_program { run(&entry.path()).unwrap().status } else { None }));
        }
    }
    files.sort();
    // Each compiler calls itself by its own name.
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace("rustc", "ori");
    Call { status: output.status.code(), printed: text(&output.stdout), said: text(&output.stderr), files }
}

/// Fails unless both compilers do the same with each line.
fn compare(lines: &[&str], compilers: impl Fn() -> [Command; 2] + Sync, name: &str) {
    let lines: Vec<(usize, &str)> = lines.iter().copied().enumerate().collect();
    for_each(&lines, |(at, line)| {
        let [ours, theirs] = compilers();
        let ours = call(ours, line, b"", &format!("{name}-{at}-ori"));
        let theirs = call(theirs, line, b"", &format!("{name}-{at}-rustc"));
        if ours == theirs { Ok(()) } else { Err(format!("\nori: {ours:#?}\nrustc: {theirs:#?}")) }
    });
}

/// The two compilers without any options.
fn bare() -> [Command; 2] {
    let mut rustc = Command::new("rustc");
    rustc.arg("+1.99.1");
    [Command::new(env!("CARGO_BIN_EXE_ori")), rustc]
}

#[test]
fn questions_are_answered_as_by_rustc() {
    for unstable in ["1", "0"] {
        let compilers = || {
            bare().map(|mut compiler| {
                compiler.env("RUSTC_BOOTSTRAP", unstable);
                compiler
            })
        };
        compare(QUESTIONS, compilers, &format!("questions-{unstable}"));
    }
}

#[test]
fn what_print_cannot_answer_is_refused() {
    let refused = [
        ("--print cfg -C target-cpu=x86-64-v3", "`-C target-cpu` other than `x86-64`"),
        ("--print cfg -C target-cpu=native", "`-C target-cpu` other than `x86-64`"),
        ("--print cfg --target aarch64-apple-darwin", "targets other than `x86_64-unknown-linux-gnu`"),
        ("--print cfg --print sysroot", "`--print=sysroot`"),
    ];
    for (at, (line, what)) in refused.into_iter().enumerate() {
        let mut compiler = Command::new(env!("CARGO_BIN_EXE_ori"));
        compiler.env("RUSTC_BOOTSTRAP", "1").args(["-Z", "unstable-options", "-C", "panic=immediate-abort"]);
        let call = call(compiler, line, b"", &format!("print-{at}"));
        assert_eq!(call.status, Some(1), "{line}: {call:?}");
        assert!(call.said.starts_with(&format!("error: ori does not support {what} yet\n")), "{line}: {call:?}");
    }
}

#[test]
fn explanations_come_in_the_colors_of_rustc() {
    let codes: Vec<String> = (0..1_000).map(|code| code.to_string()).collect();
    for_each(&codes, |code| {
        let [ours, theirs] =
            bare().map(|mut compiler| text(&compiler.args(["--color=always", "--explain", code]).output().unwrap()));
        if ours == theirs { Ok(()) } else { Err(format!("\nori: {ours}\nrustc: {theirs}")) }
    });
}

/// What a command shows on a terminal.
fn on_terminal(mut command: Command) -> String {
    let terminal = openpty(None, None).unwrap();
    let mut running = command.stdout(terminal.slave).spawn().unwrap();
    // From now on only the command itself has the terminal open.
    drop(command);
    let mut shown = vec![];
    #[expect(clippy::let_underscore_must_use, reason = "the error says that nobody has it open any more")]
    let _ = File::from(terminal.master).read_to_end(&mut shown);
    assert!(running.wait().unwrap().success());
    String::from_utf8(shown).unwrap()
}

#[test]
fn explanations_come_in_the_program_for_reading() {
    let folder = Folder::new("pagers");
    for name in ["less", "unknown"] {
        script(&folder.file(name), "#!/bin/sh\necho \"called as $0 $@ with\"\nexec cat\n");
    }
    let path = format!("{}:{}", folder.file("").display(), std::env::var("PATH").unwrap());
    for pager in [None, Some("less"), Some("unknown"), Some("/does/not/exist")] {
        for color in ["auto", "always", "never"] {
            let [ours, theirs] = bare().map(|mut compiler| {
                compiler.env("PATH", &path).env_remove("PAGER").args(["--color", color, "--explain", "E0308"]);
                compiler.envs(pager.map(|pager| ("PAGER", pager)));
                on_terminal(compiler)
            });
            assert!(ours.contains("Expected type did not match the received type"), "{ours}");
            // If the program is missing, rustc shows colors even to somebody who wants none.
            if pager == Some("/does/not/exist") && color == "never" {
                assert!(!ours.contains('\x1b') && theirs.contains('\x1b'));
            } else {
                assert_eq!(ours, theirs, "with {pager:?} and colors: {color}");
            }
        }
    }
}

#[test]
fn command_lines_are_read_as_by_rustc() {
    compare(LINES, || [ori(), rustc()], "lines");
}

#[test]
fn a_program_can_come_from_standard_input() {
    let right = std::fs::read(seven()).unwrap();
    let wrong =
        b"#![no_std]\n#![no_main]\n#[panic_handler]\nfn panic(_: &core::panic::PanicInfo) -> ! {\n    true\n}\n";
    let programs: [(&str, &[u8], i32); 3] = [("right", &right, 0), ("wrong", wrong, 1), ("no-text", b"\xff", 1)];
    for (name, program, status) in programs {
        let ours = call(ori(), "-o program -", program, &format!("input-{name}-ori"));
        let theirs = call(rustc(), "-o program -", program, &format!("input-{name}-rustc"));
        assert_eq!(ours, theirs, "{name}");
        assert_eq!(ours.status, Some(status), "{name}: {ours:?}");
    }
}

#[test]
fn a_program_can_go_to_standard_output() {
    let folder = Folder::new("to-standard-output");
    let output = ori().arg(seven()).args(["-o", "-"]).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let program = folder.file("program");
    // Another process writes it, so that no program that starts meanwhile has it open.
    let mut copy =
        Command::new("install").args(["-m", "755", "/dev/stdin"]).arg(&program).stdin(Stdio::piped()).spawn();
    let copy = copy.as_mut().unwrap();
    copy.stdin.take().unwrap().write_all(&output.stdout).unwrap();
    assert!(copy.wait().unwrap().success());
    assert_eq!(run(&program).unwrap().status, Some(7));
}

#[test]
fn no_program_goes_to_a_terminal() {
    for kind in ["link", "obj"] {
        let [ours, theirs] = [ori(), rustc()].map(|mut compiler| {
            let terminal = openpty(None, None).unwrap();
            compiler.arg(seven()).args(["--emit", kind, "-o", "-"]).stdout(terminal.slave).stderr(Stdio::piped());
            text(&compiler.spawn().unwrap().wait_with_output().unwrap())
        });
        assert_eq!(ours, theirs);
        assert!(ours.contains(&format!("binary output type `{kind}` to stdout, but stdout is a tty")), "{ours}");
    }
}

#[test]
fn the_version_says_which_rust_ori_understands() {
    let [ours, theirs] = bare().map(|mut compiler| {
        let said = String::from_utf8(compiler.arg("-vV").output().unwrap().stdout).unwrap();
        said.lines().map(String::from).collect::<Vec<_>>()
    });
    assert!(
        ours[0].starts_with(&format!("ori {} (front end of {})", env!("CARGO_PKG_VERSION"), theirs[0])),
        "{ours:?}"
    );
    assert_eq!(ours[1], "binary: ori");
    let theirs: Vec<_> = theirs.into_iter().filter(|line| !line.starts_with("LLVM")).collect();
    assert_eq!(ours[2..], theirs[2..]);
}

#[test]
fn the_lints_are_listed_with_those_that_nobody_looks_for() {
    let [ours, theirs] = bare().map(|mut compiler| {
        let said = String::from_utf8(compiler.args(["-W", "help"]).output().unwrap().stdout).unwrap();
        let (list, end) = said.trim_end().rsplit_once('\n').unwrap();
        (list.to_owned(), end.to_owned())
    });
    assert_eq!(ours.0, theirs.0);
    let missing: Vec<&str> = ours.1.strip_prefix("ori does not look for these yet: ").unwrap().split(", ").collect();
    for (lint, is_missing) in [("unconditional-panic", true), ("unused-variables", false)] {
        assert_eq!(missing.contains(&lint), is_missing, "{lint}: {missing:?}");
    }
}

#[test]
fn whoever_asks_for_the_times_of_the_steps_gets_them() {
    let folder = Folder::new("times");
    let [ours, theirs] = [ori(), rustc()].map(|mut compiler| {
        compiler.args(["-Z", "unstable-options", "--error-format=json", "--json=timings", "-o"]);
        let output = compiler.arg(folder.file("program")).arg(seven()).output().unwrap();
        let said = String::from_utf8(output.stderr).unwrap();
        // Everything but the time itself.
        said.lines().map(|line| line.split("\"timestamp\":").next().unwrap().to_owned()).collect::<Vec<_>>()
    });
    assert!(ours.iter().any(|line| line.contains("codegen")), "{ours:?}");
    assert_eq!(ours, theirs);
}

#[test]
fn a_crash_is_not_blamed_on_the_program() {
    let output = ori().args(["-Z", "treat-err-as-bug"]).arg(tests().join("mistakes/each-step.rs")).output().unwrap();
    let said = text(&output);
    assert_eq!(output.status.code(), Some(101), "{said}");
    let version = format!("note: ori {}", env!("CARGO_PKG_VERSION"));
    for part in ["error: this is a mistake in ori, not in the program", &version, "type-checking `twice`"] {
        assert!(said.contains(part), "{part} is missing in {said}");
    }
}

#[test]
fn a_reader_who_has_read_enough_is_no_mistake() {
    for question in ["--help", "-vV", "-Whelp", "-Chelp", "--explain=E0308"] {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let output = Command::new(env!("CARGO_BIN_EXE_ori")).arg(question).stdout(writer).output().unwrap();
        assert!(output.stderr.is_empty(), "{question}: {}", text(&output));
    }
}
