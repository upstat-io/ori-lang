//! What ends up on the disk, and what does not.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

mod support;

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output, Stdio};

use nix::sys::signal::Signal;
use support::{Folder, at_most, ori, root, rustc, text};

/// A program that ends with the status 7.
fn seven() -> PathBuf {
    root().join("compiler/ori_driver/tests/output/seven.rs")
}

fn names(folder: &Folder) -> Vec<String> {
    let entries = std::fs::read_dir(folder.file("")).unwrap();
    let mut names: Vec<String> = entries.map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

fn succeeds(output: Output) -> Output {
    assert!(output.status.success(), "{}", text(&output));
    output
}

fn status(program: &Path) -> Option<i32> {
    std::process::Command::new(program).status().unwrap().code()
}

#[test]
fn a_program_and_nothing_else() {
    let folder = Folder::new("only-the-program");
    succeeds(ori().arg(seven()).arg("-o").arg(folder.file("program")).output().unwrap());
    assert_eq!(names(&folder), ["program"]);
    assert_eq!(status(&folder.file("program")), Some(7));
}

#[test]
fn a_program_is_named_after_its_crate() {
    let folder = Folder::new("named-after-the-crate");
    succeeds(ori().arg(seven()).arg("--out-dir").arg(folder.file("")).output().unwrap());
    succeeds(ori().arg(seven()).args(["--crate-name", "other", "--out-dir"]).arg(folder.file("")).output().unwrap());
    succeeds(ori().arg(seven()).args(["-C", "extra-filename=-1a", "--out-dir"]).arg(folder.file("")).output().unwrap());
    assert_eq!(names(&folder), ["other", "seven", "seven-1a"]);
}

#[test]
fn an_object_file_can_be_linked_by_others() {
    let folder = Folder::new("object");
    let object = folder.file("seven.o");
    succeeds(ori().arg(seven()).arg("--emit=obj").arg("-o").arg(&object).output().unwrap());
    assert_eq!(names(&folder), ["seven.o"]);
    let program = folder.file("program");
    succeeds(std::process::Command::new("cc").arg(&object).arg("-o").arg(&program).output().unwrap());
    assert_eq!(status(&program), Some(7));
}

#[test]
fn an_object_file_and_a_program() {
    let folder = Folder::new("both");
    succeeds(ori().arg(seven()).args(["--emit=obj,link", "--out-dir"]).arg(folder.file("")).output().unwrap());
    assert_eq!(names(&folder), ["seven", "seven.o"]);
    assert_eq!(status(&folder.file("seven")), Some(7));
}

#[test]
fn the_steps_in_between_are_kept_on_request() {
    let folder = Folder::new("steps");
    succeeds(ori().arg(seven()).args(["-C", "save-temps", "--out-dir"]).arg(folder.file("")).output().unwrap());
    let names = names(&folder);
    assert!(names.contains(&"seven.graph".to_owned()), "{names:?}");
    assert!(names.iter().any(|name| name.ends_with(".o")), "{names:?}");
    let graph = ori_graph::File::open(&folder.file("seven.graph")).unwrap();
    let module = graph.view();
    assert!((0..module.len()).any(|at| module.item(at).symbol == "main"));
}

#[test]
fn files_for_make() {
    let folder = Folder::new("dep-info");
    succeeds(ori().arg(seven()).args(["--emit=dep-info,link", "--out-dir"]).arg(folder.file("")).output().unwrap());
    assert_eq!(names(&folder), ["seven", "seven.d"]);
    let rule = std::fs::read_to_string(folder.file("seven.d")).unwrap();
    assert!(rule.contains("seven:") && rule.contains("seven.rs"), "{rule}");
}

#[test]
fn files_for_make_need_no_compiling() {
    let folder = Folder::new("only-dep-info");
    let frame =
        "#![no_std]\n#![no_main]\n#[panic_handler]\nfn panic(_: &core::panic::PanicInfo) -> ! {\n    loop {}\n}\n";
    // A type that does not fit, something that ori does not support, and a name that nothing has.
    let programs = [("true", 0), ("[1, 2][0]", 0), ("nothing", 1)];
    for (at, (result, status)) in programs.into_iter().enumerate() {
        let program = format!("{frame}#[unsafe(no_mangle)]\nextern \"C\" fn main() -> i32 {{\n    {result}\n}}\n");
        let source = folder.file(&format!("program-{at}.rs"));
        std::fs::write(&source, program).unwrap();
        let [ours, theirs] = [("ori", ori()), ("rustc", rustc())].map(|(name, mut compiler)| {
            let out = folder.file(name).join(at.to_string());
            std::fs::create_dir_all(&out).unwrap();
            let output = compiler.args(["--emit=dep-info", "-o", "program.d"]).arg(&source).current_dir(&out).output();
            let output = output.unwrap();
            assert_eq!(output.status.code(), Some(status), "{name} with {result}: {}", text(&output));
            let files: Vec<_> = std::fs::read_dir(&out).unwrap().map(|entry| entry.unwrap().file_name()).collect();
            (text(&output), files, std::fs::read_to_string(out.join("program.d")).ok())
        });
        assert_eq!(ours, theirs, "with {result}");
    }
}

#[test]
fn a_source_that_can_be_read_only_once() {
    let folder = Folder::new("read-once");
    let program = folder.file("program");
    let source = std::fs::read(seven()).unwrap();
    let pipe = folder.file("part.rs");
    succeeds(Command::new("mkfifo").arg(&pipe).output().unwrap());
    let whole = folder.file("whole.rs");
    std::fs::write(&whole, "#![no_std]\n#![no_main]\nmod part;\n").unwrap();
    // Without the lines that only the root of a crate can have.
    let inside: Vec<u8> = source
        .split_inclusive(|byte| *byte == b'\n')
        .filter(|line| !line.starts_with(b"#!"))
        .collect::<Vec<_>>()
        .concat();
    for (file, text) in [(Path::new("/dev/stdin"), &source), (&pipe, &source), (&whole, &inside)] {
        let mut compiler = ori();
        compiler.args(["--crate-name", "once", "-o"]).arg(&program).arg(file);
        let mut compiler = at_most(60, &compiler);
        let mut running = compiler.stdin(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        match file.is_absolute() && file.starts_with("/dev") {
            true => running.stdin.take().unwrap().write_all(text).unwrap(),
            // That waits until somebody opens the pipe to read it.
            false => std::fs::write(&pipe, text).unwrap(),
        }
        succeeds(running.wait_with_output().unwrap());
        assert_eq!(status(&program), Some(7), "from {}", file.display());
        std::fs::remove_file(&program).unwrap();
    }
}

/// How a compiler ends that says something to nobody.
fn unheard(mut compiler: Command) -> ExitStatus {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    compiler.stdout(writer.try_clone().unwrap()).stderr(writer).status().unwrap()
}

#[test]
fn a_compiler_ends_quietly_when_nobody_listens_any_more() {
    let folder = Folder::new("unheard");
    let wrong = root().join("compiler/ori_driver/tests/mistakes/a-second-value.rs");
    for (name, compiler) in [("ori", ori as fn() -> Command), ("rustc", rustc)] {
        for arguments in [["--error-format=short"], ["--error-format=json"], ["--print=cfg"]] {
            let mut compiler = compiler();
            compiler.args(arguments).arg("--out-dir").arg(folder.file("")).arg(&wrong);
            assert_eq!(unheard(compiler).signal(), Some(Signal::SIGPIPE as i32), "{name} with {arguments:?}");
        }
    }
}

#[test]
fn nothing_is_left_when_nobody_reads_what_the_linker_says() {
    let folder = Folder::new("unheard-linker");
    for (at, linker) in
        ["linker=/does/not/exist", "link-arg=-ldoes_not_exist", "link-arg=-Wl,--verbose"].iter().enumerate()
    {
        let out = folder.file(&at.to_string());
        std::fs::create_dir(&out).unwrap();
        let mut compiler = ori();
        compiler.args(["-W", "linker_messages", "-C", linker, "-o"]).arg(out.join("program")).arg(seven());
        assert_eq!(unheard(compiler).signal(), Some(Signal::SIGPIPE as i32), "with {linker}");
        let left: Vec<_> = std::fs::read_dir(&out).unwrap().map(|entry| entry.unwrap().file_name()).collect();
        assert!(left.iter().all(|name| name == "program"), "with {linker}: {left:?}");
    }
}

#[test]
fn a_device_is_written_to_and_stays() {
    succeeds(ori().arg(seven()).args(["-o", "/dev/null"]).output().unwrap());
    let kind = std::fs::metadata("/dev/null").unwrap().file_type();
    assert!(!kind.is_file());
}

#[test]
fn an_old_program_that_still_runs_is_replaced() {
    let folder = Folder::new("replaced");
    let program = folder.file("program");
    // A program that waits until its input ends. Writing into its file would fail as long as it runs. Another process
    // makes it, since what this one has open for writing is open in everything that other tests start meanwhile.
    succeeds(std::process::Command::new("cp").arg("/usr/bin/cat").arg(&program).output().unwrap());
    let mut old = std::process::Command::new(&program);
    let mut old = old.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).spawn().unwrap();
    succeeds(ori().arg(seven()).arg("-o").arg(&program).output().unwrap());
    assert_eq!(status(&program), Some(7));
    drop(old.stdin.take());
    assert!(old.wait().unwrap().success());
}

#[test]
fn many_compilers_write_the_same_file_at_once() {
    let folder = Folder::new("at-once");
    let program = folder.file("program");
    let running: Vec<_> = (0..8).map(|_| ori().arg(seven()).arg("-o").arg(&program).spawn().unwrap()).collect();
    for compiler in running {
        succeeds(compiler.wait_with_output().unwrap());
    }
    assert_eq!(names(&folder), ["program"]);
    assert_eq!(status(&program), Some(7));
}

#[test]
fn nothing_is_left_when_something_goes_wrong() {
    let (ours, theirs) = (Folder::new("goes-wrong"), Folder::new("goes-wrong-in-rustc"));
    let fails = |arguments: &[&str]| {
        let outputs = [(ori(), &ours), (rustc(), &theirs)].map(|(mut compiler, folder)| {
            compiler.arg(seven()).args(arguments).args(["-o", "program"]).current_dir(folder.file("")).output().unwrap()
        });
        assert_eq!(names(&ours), [""; 0], "after {arguments:?}");
        outputs.map(|output| {
            assert_eq!(output.status.code(), Some(1), "{}", text(&output));
            String::from_utf8(output.stderr).unwrap()
        })
    };
    let [ours, theirs] = fails(&["-C", "linker=/does/not/exist"]);
    assert_eq!(ours, theirs);
    assert!(ours.contains("linker `/does/not/exist` not found"), "{ours}");
    // Past the first line, the linker speaks for itself, and rustc brings its own.
    let [ours, theirs] = fails(&["-C", "link-arg=-ldoes_not_exist"]);
    assert_eq!(ours.lines().next(), theirs.lines().next());
    assert!(ours.starts_with("error: linking with `cc` failed: exit status: 1\n"), "{ours}");
    assert!(ours.contains("-ldoes_not_exist"), "{ours}");
}

#[test]
fn a_folder_that_cannot_be_written_to() {
    let folder = Folder::new("read-only");
    let closed = folder.file("closed");
    std::fs::create_dir_all(&closed).unwrap();
    std::fs::set_permissions(&closed, PermissionsExt::from_mode(0o555)).unwrap();
    let output = ori().arg(seven()).arg("-o").arg(closed.join("program")).output().unwrap();
    std::fs::set_permissions(&closed, PermissionsExt::from_mode(0o755)).unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output).contains("could not write output to"), "{}", text(&output));
}

#[test]
fn what_would_be_missing_is_refused_by_name() {
    let folder = Folder::new("refused");
    let refusals: [(&[&str], &str); 22] = [
        (&["--target", "aarch64-unknown-linux-gnu"], "targets other than `x86_64-unknown-linux-gnu`"),
        (&["--crate-type", "rlib"], "crates that are not programs"),
        (&["--crate-type", "cdylib"], "crates that are not programs"),
        (&["--crate-type", "dylib"], "crates that are not programs"),
        (&["--crate-type", "staticlib"], "crates that are not programs"),
        (&["--crate-type", "proc-macro"], "crates that are not programs"),
        (&["--crate-type", "bin,cdylib"], "crates that are not programs"),
        (&["--print", "link-args"], "`--print=link-args`"),
        (&["-C", "target-cpu=haswell"], "`-C target-cpu` other than `x86-64`"),
        (&["--emit=asm"], "`--emit=asm`"),
        (&["--emit=metadata"], "`--emit=metadata`"),
        (&["--emit=mir"], "`--emit=mir`"),
        (&["--emit=llvm-ir"], "`--emit=llvm-ir`"),
        (&["--emit=llvm-bc"], "`--emit=llvm-bc`"),
        (&["--emit=thin-link-bitcode"], "`--emit=thin-link-bitcode`"),
        (&["-C", "target-feature=+crt-static"], "`+crt-static`"),
        (&["-C", "linker-flavor=gnu-cc"], "`-C linker-flavor`"),
        (&["-Z", "sanitizer=address"], "`-Z sanitizer`"),
        (&["-C", "instrument-coverage"], "`-C instrument-coverage`"),
        (&["-C", "profile-generate"], "`-C profile-generate`"),
        (&["-Z", "stack-protector=all"], "`-Z stack-protector`"),
        (&["-Z", "cf-protection=full"], "`-Z cf-protection`"),
    ];
    for (arguments, what) in refusals {
        let output = ori().arg(seven()).args(arguments).arg("--out-dir").arg(folder.file("")).output().unwrap();
        let said = text(&output);
        assert_eq!(output.status.code(), Some(1), "{arguments:?}: {said}");
        let named = said.lines().any(|line| line.starts_with("error: ori does not support ") && line.contains(what));
        assert!(named, "{arguments:?}: {said}");
        assert_eq!(names(&folder), [""; 0], "after {arguments:?}");
    }
}

#[test]
fn missing_debug_information_is_said_and_no_reason_to_stop() {
    let folder = Folder::new("debug-information");
    let output = ori().arg(seven()).arg("-g").arg("-o").arg(folder.file("program")).output().unwrap();
    let said = text(&succeeds(output));
    assert!(said.contains("warning: ori does not support debug information yet"), "{said}");
    assert_eq!(status(&folder.file("program")), Some(7));
}
