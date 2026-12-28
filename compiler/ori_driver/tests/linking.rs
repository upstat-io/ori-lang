//! What the linker is given, and when it is not even called.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

mod support;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;
use support::{Folder, Seen, ori, root, run, rustc, script, text};

/// What every program here begins with.
const FRAME: &str = r#"#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[unsafe(no_mangle)]
extern "C" fn rust_eh_personality() {}

#[link(name = "c")]
unsafe extern "C" {}
"#;

/// Writes a program and gives its place.
fn write(folder: &Folder, body: &str) -> PathBuf {
    let path = folder.file("source.rs");
    std::fs::write(&path, format!("{FRAME}\n{body}")).unwrap();
    path
}

/// Compiles C code, into an object file and into a library with nothing else in it.
fn library(folder: &Folder, name: &str, code: &str) {
    let source = folder.file(&format!("{name}.c"));
    std::fs::write(&source, code).unwrap();
    let object = folder.file(&format!("{name}.o"));
    let compiled = Command::new("cc").args(["-c", "-fPIC", "-o"]).arg(&object).arg(&source).output().unwrap();
    assert!(compiled.status.success(), "{}", text(&compiled));
    let archive = folder.file(&format!("lib{name}.a"));
    let packed = Command::new("ar").arg("rcs").arg(archive).arg(&object).output().unwrap();
    assert!(packed.status.success(), "{}", text(&packed));
}

/// A library, and another one that needs it.
fn libraries(folder: &Folder) {
    library(folder, "inner", "int inner(int x) { return x + 1; }\n");
    library(folder, "outer", "int inner(int);\nint outer(int x) { return inner(x) * 2; }\n");
}

const CALLS_OUTER: &str = r#"
unsafe extern "C" {
    safe fn outer(of: i32) -> i32;
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    outer(4)
}
"#;

#[test]
fn a_library_may_be_named_before_the_one_that_needs_it() {
    let folder = Folder::new("order-of-libraries");
    libraries(&folder);
    let named =
        "#[link(name = \"inner\")]\nunsafe extern \"C\" {}\n#[link(name = \"outer\")]\nunsafe extern \"C\" {}\n";
    let ways: [(&str, &[&str]); 4] = [
        (named, &[]),
        ("", &["-l", "inner", "-l", "outer"]),
        ("", &["-l", "outer", "-l", "inner"]),
        ("", &["-l", "static=inner", "-l", "static=outer"]),
    ];
    for (attributes, arguments) in ways {
        let source = write(&folder, &format!("{attributes}{CALLS_OUTER}"));
        for (name, mut compiler) in [("ori", ori()), ("rustc", rustc())] {
            let program = folder.file(name);
            let output = compiler.arg("-L").arg(folder.file("")).args(arguments).arg("-o").arg(&program).arg(&source);
            let output = output.output().unwrap();
            assert!(output.status.success(), "{name} with {arguments:?}: {}", text(&output));
            assert_eq!(run(&program), Ok(Seen { status: Some(10), printed: vec![] }), "{name} with {arguments:?}");
        }
    }
}

#[test]
fn arguments_can_come_before_everything_else() {
    let folder = Folder::new("first-arguments");
    libraries(&folder);
    let source = write(&folder, CALLS_OUTER);
    let first = ["-Z", "pre-link-arg=outer.o", "-Z", "pre-link-args=inner.o -Wl,--no-gc-sections"];
    let output = ori().args(first).args(["-o", "program"]).arg(source).current_dir(folder.file("")).output().unwrap();
    assert!(output.status.success(), "{}", text(&output));
    assert_eq!(run(&folder.file("program")), Ok(Seen { status: Some(10), printed: vec![] }));
}

#[test]
fn what_is_wrong_with_a_library_is_said_instead_of_linking() {
    let folder = Folder::new("wrong-libraries");
    let is_static = "#[link(name = \"inner\", kind = \"static\")]\nunsafe extern \"C\" {}\n";
    let mistakes: [(&str, &[&str]); 4] = [
        ("", &["-l", "inner:other"]),
        ("", &["-l", "framework=inner"]),
        (is_static, &["-l", "static:-bundle=inner"]),
        (is_static, &["-l", "inner:one", "-l", "inner:two"]),
    ];
    for (attributes, arguments) in mistakes {
        let source = write(&folder, &format!("{attributes}{CALLS_OUTER}"));
        let [ours, theirs] = [ori(), rustc()].map(|mut compiler| {
            compiler.arg("-L").arg(folder.file("")).args(arguments).arg("-o").arg(folder.file("program")).arg(&source);
            let output = compiler.output().unwrap();
            assert_eq!(output.status.code(), Some(1), "{arguments:?}: {}", text(&output));
            assert!(!folder.file("program").exists(), "after {arguments:?}");
            String::from_utf8(output.stderr).unwrap()
        });
        assert_eq!(ours, theirs, "with {arguments:?}");
    }
}

const SEVEN: &str = r#"
#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    7
}
"#;

#[test]
fn a_simple_program_needs_no_other_linker() {
    let folder = Folder::new("alone");
    let program = folder.file("program");
    let source = write(&folder, SEVEN);
    let ways: [&[&str]; 4] = [&[], &["-l", "m"], &["-C", "strip=symbols"], &["-C", "relocation-model=pie"]];
    for arguments in ways {
        // Nothing can be found that could help.
        let output = ori().env("PATH", "").args(arguments).arg("-o").arg(&program).arg(&source).output().unwrap();
        assert!(output.status.success(), "with {arguments:?}: {}", text(&output));
        assert_eq!(run(&program), Ok(Seen { status: Some(7), printed: vec![] }), "with {arguments:?}");
    }
}

/// Code that comes before the program, options, and variables of the environment.
type Unusual<'a> = (&'a str, &'a [&'a str], &'a [(&'a str, &'a str)]);

#[test]
fn what_is_unusual_goes_through_the_linker_of_the_system() {
    let folder = Folder::new("not-alone");
    let path = std::env::var("PATH").unwrap();
    let cc = std::env::split_paths(&path).map(|folder| folder.join("cc")).find(|cc| cc.exists()).unwrap();
    // It notes that it was called.
    std::fs::create_dir(folder.file("tools")).unwrap();
    let note = folder.file("called");
    script(&folder.file("tools/cc"), &format!("#!/bin/sh\n: >{}\nexec {} \"$@\"\n", note.display(), cc.display()));
    let path = format!("{}:{path}", folder.file("tools").display());
    // Another part of the C library, with nothing in it.
    std::fs::write(folder.file("libm.a"), "!<arch>\n").unwrap();
    let place = folder.file("");
    let place = place.to_str().unwrap();

    let offers_its_own = "#[unsafe(no_mangle)]\nextern \"C\" fn getpid() -> i32 {\n    3\n}\n";
    let cases: [Unusual; 11] = [
        ("", &["-C", "linker=cc"], &[]),
        ("", &["-C", "link-arg=-Wl,-O1"], &[]),
        ("", &["-Z", "pre-link-arg=-Wl,-O1"], &[]),
        ("", &["-C", "default-linker-libraries"], &[]),
        ("", &["-C", "link-dead-code"], &[]),
        ("", &["-C", "relocation-model=static"], &[]),
        ("", &["-C", "relro-level=partial"], &[]),
        ("", &["-l", "m", "-L", place], &[]),
        ("", &["-l", "dylib:-as-needed=m"], &[]),
        ("", &[], &[("LIBRARY_PATH", place)]),
        (offers_its_own, &[], &[]),
    ];
    let program = folder.file("program");
    for (more, arguments, variables) in cases {
        let source = write(&folder, &format!("{more}{SEVEN}"));
        let mut compiler = ori();
        compiler.env("PATH", &path).envs(variables.iter().copied()).args(arguments).arg("-o").arg(&program).arg(source);
        let output = compiler.output().unwrap();
        assert!(output.status.success(), "with {arguments:?} {variables:?}: {}", text(&output));
        assert_eq!(run(&program), Ok(Seen { status: Some(7), printed: vec![] }), "with {arguments:?} {variables:?}");
        std::fs::remove_file(&note)
            .unwrap_or_else(|_| panic!("no other linker with {more:?} {arguments:?} {variables:?}"));
    }
    // So it says that it was not called, too.
    let output = ori().env("PATH", &path).arg("-o").arg(&program).arg(write(&folder, SEVEN)).output().unwrap();
    assert!(output.status.success() && !note.exists(), "{}", text(&output));
}

#[test]
fn what_c_calls_before_the_program_is_called() {
    let folder = Folder::new("start-of-c");
    let body = r#"
unsafe extern "C" {
    safe fn _exit(status: i32) -> !;
}

#[unsafe(no_mangle)]
extern "C" fn __gmon_start__() {
    _exit(33)
}
"#;
    let source = write(&folder, &format!("{body}{SEVEN}"));
    for (name, mut compiler) in [("ori", ori()), ("rustc", rustc())] {
        let program = folder.file(name);
        let output = compiler.arg("-o").arg(&program).arg(&source).output().unwrap();
        assert!(output.status.success(), "{name}: {}", text(&output));
        assert_eq!(run(&program), Ok(Seen { status: Some(33), printed: vec![] }), "{name}");
    }
}

#[test]
fn small_arguments_that_c_puts_on_the_stack() {
    let folder = Folder::new("stack-arguments");
    // Types, how many bits they have, and what is handed over in them.
    let kinds: [(&str, u32, &[i64]); 9] = [
        ("i8", 8, &[-128, -1, 0, 127]),
        ("u8", 8, &[0, 128, 255]),
        ("i16", 16, &[-32_768, -1, 32_767]),
        ("u16", 16, &[0, 32_768, 65_535]),
        ("i32", 32, &[i32::MIN as i64, -1, i32::MAX as i64]),
        ("u32", 32, &[0, 1 << 31, u32::MAX as i64]),
        ("i64", 64, &[i64::MIN, -1, i64::MAX]),
        ("bool", 8, &[0, 1]),
        ("char", 32, &[0x41, 0x10_FFFF]),
    ];
    let [mut taken, mut declared, mut called] = [const { String::new() }; 3];
    for (kind, bits, values) in kinds {
        taken += &format!(
            "#[unsafe(no_mangle)]\nextern \"C\" fn take_{kind}(_: i32, _: i32, _: i32, _: i32, _: i32, _: i32, it: {kind}) \
             -> i64 {{\n    it as i64\n}}\n"
        );
        declared += &format!("long take_{kind}(int, int, int, int, int, int, unsigned long);\n");
        for value in values {
            // For the caller all are of the largest type, with something else beside the bits that count.
            let own = u64::MAX >> (64 - bits);
            let whole = *value as u64 & own | 0x5A5A_5A5A_5A5A_5A5A & !own;
            called += &format!("    printf(\"%ld\\n\", take_{kind}(1, 2, 3, 4, 5, 6, {whole}u));\n");
        }
    }
    let source = write(&folder, &taken);
    let caller = folder.file("caller.c");
    std::fs::write(&caller, format!("#include <stdio.h>\n{declared}int main(void) {{\n{called}}}\n")).unwrap();
    let printed: String = kinds.iter().flat_map(|(_, _, values)| *values).map(|value| format!("{value}\n")).collect();
    for (name, mut compiler) in [("ori", ori()), ("rustc", rustc())] {
        let object = folder.file(&format!("{name}.o"));
        let compiled = compiler.arg("--emit=obj").arg("-o").arg(&object).arg(&source).output().unwrap();
        assert!(compiled.status.success(), "{name}: {}", text(&compiled));
        let program = folder.file(name);
        let linked = Command::new("cc").arg("-o").arg(&program).args([&caller, &object]).output().unwrap();
        assert!(linked.status.success(), "{name}: {}", text(&linked));
        let seen = run(&program).unwrap();
        assert_eq!((seen.status, String::from_utf8(seen.printed).unwrap()), (Some(0), printed.clone()), "{name}");
    }
}

/// Does what the system expects of a program, with nothing from the C library.
const START: &str = "
    .globl _start
_start:
    call main
    mov %eax, %edi
    mov $60, %eax
    syscall
    .section .note.GNU-stack,\"\",@progbits
";

#[test]
fn a_linker_can_be_named_instead_of_a_c_compiler() {
    let folder = Folder::new("direct-linker");
    let start = folder.file("start.s");
    std::fs::write(&start, START).unwrap();
    let assembled = Command::new("cc").args(["-c", "start.s"]).current_dir(folder.file("")).output().unwrap();
    assert!(assembled.status.success(), "{}", text(&assembled));
    let source = folder.file("source.rs");
    std::fs::write(&source, format!("{}{SEVEN}", FRAME.split("#[link(").next().unwrap())).unwrap();
    // LLVM's linker comes with rustc, under a name that says nothing about the system that it is for.
    let sysroot = String::from_utf8(rustc().args(["--print", "sysroot"]).output().unwrap().stdout).unwrap();
    let lld = format!("{}/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld", sysroot.trim_end());
    let ways: [&[&str]; 3] = [
        &["-C", "relocation-model=static"],
        &["-C", "link-arg=--dynamic-linker=/lib64/ld-linux-x86-64.so.2"],
        &["-C", "relocation-model=static", "-C", "strip=symbols", "-C", "relro-level=partial"],
    ];
    for linker in ["ld", &lld] {
        for arguments in ways {
            for (name, mut compiler) in [("ori", ori()), ("rustc", rustc())] {
                let program = folder.file(name);
                compiler.arg("-C").arg(format!("linker={linker}")).args(["-C", "link-arg=start.o"]).args(arguments);
                compiler.arg("-o").arg(&program).arg(&source).current_dir(folder.file(""));
                let output = compiler.output().unwrap();
                assert!(output.status.success(), "{name} with {linker} {arguments:?}: {}", text(&output));
                let seen = Seen { status: Some(7), printed: vec![] };
                assert_eq!(run(&program), Ok(seen), "{name} with {linker} {arguments:?}");
            }
        }
    }
}

#[test]
fn functions_that_nobody_calls_are_there_on_request() {
    let folder = Folder::new("unused-functions");
    let source = write(&folder, &format!("#[allow(dead_code)]\nfn nobody_calls_this() -> i32 {{\n    77\n}}\n{SEVEN}"));
    for (arguments, is_there) in [(&[][..], false), (&["-C", "link-dead-code"], true)] {
        for (name, mut compiler) in [("ori", ori()), ("rustc", rustc())] {
            let program = folder.file(name);
            let output = compiler.args(arguments).arg("-o").arg(&program).arg(&source).output().unwrap();
            assert!(output.status.success(), "{name} with {arguments:?}: {}", text(&output));
            let names = text(&Command::new("nm").arg(&program).output().unwrap());
            assert_eq!(names.contains("nobody_calls_this"), is_there, "{name} with {arguments:?}: {names}");
        }
    }
}

#[test]
fn a_function_that_nobody_has_is_named() {
    let folder = Folder::new("nobody-has-it");
    let body = r#"
unsafe extern "C" {
    safe fn there_is_no_such_function() -> i32;
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    there_is_no_such_function()
}
"#;
    let output = ori().arg("-o").arg(folder.file("program")).arg(write(&folder, body)).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let said = text(&output);
    assert!(said.contains("undefined reference to `there_is_no_such_function'"), "{said}");
    assert_eq!(names(&folder.file("")), ["source.rs"]);
}

/// What ends a compiler from outside: Ctrl-C, another program, and a terminal that is closed.
const ENDS: [Signal; 3] = [Signal::SIGINT, Signal::SIGTERM, Signal::SIGHUP];

fn seven() -> PathBuf {
    root().join("compiler/ori_driver/tests/output/seven.rs")
}

fn names(folder: &Path) -> Vec<OsString> {
    std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name()).collect()
}

#[test]
fn nothing_is_left_of_a_build_that_is_ended_while_it_links() {
    let folder = Folder::new("ended-while-linking");
    for signal in ENDS {
        // A linker that sends a signal to who has called it, and is not done before that one is gone.
        let linker = folder.file("linker");
        let number = signal as i32;
        script(&linker, &format!("#!/bin/sh\nkill -{number} \"$PPID\"\nexec tail -f /dev/null --pid=\"$PPID\"\n"));

        let out = folder.file(signal.as_str());
        std::fs::create_dir(&out).unwrap();
        let mut compiler = ori();
        compiler.arg("-C").arg(format!("linker={}", linker.display())).arg("-o").arg(out.join("program")).arg(seven());
        let output = compiler.output().unwrap();
        assert_eq!(output.status.code(), Some(1), "{signal}: {}", text(&output));
        assert_eq!(names(&out), [""; 0], "after {signal}");
    }
}

#[test]
fn nothing_is_left_of_a_build_that_is_ended_when_it_begins_to_write() {
    let folder = Folder::new("ended-while-writing");
    for (at, signal) in ENDS.repeat(10).into_iter().enumerate() {
        let out = folder.file(&at.to_string());
        std::fs::create_dir(&out).unwrap();
        let mut compiler = ori();
        let mut compiler =
            compiler.arg("-o").arg(out.join("program")).arg(seven()).stderr(Stdio::piped()).spawn().unwrap();
        // Without a pause, since it writes for less than a thousandth of a second.
        while names(&out).is_empty() && compiler.try_wait().unwrap().is_none() {}
        if compiler.try_wait().unwrap().is_none() {
            kill(Pid::from_raw(compiler.id().try_into().unwrap()), signal).unwrap();
        }
        let output = compiler.wait_with_output().unwrap();
        assert!(output.status.code().is_some(), "{signal} ends it before it can clean up");
        assert_eq!(String::from_utf8(output.stderr).unwrap(), "", "after {signal}");
        // It may have been faster than the signal.
        let left: Vec<_> = names(&out).into_iter().filter(|name| name != "program").collect();
        assert_eq!(left, [""; 0], "after {signal}");
    }
}
