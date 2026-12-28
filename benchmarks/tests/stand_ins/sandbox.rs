//! What a program can reach from inside the sandbox, and how much it can use there.

use std::fs::File;
use std::net::TcpListener;
use std::path::Path;
use std::time::Instant;

use benchmarks::launch::{Limits, Order, Way};
use benchmarks::outcome::End;
use benchmarks::process::{Launcher, Ran};
use benchmarks::sandbox;
use rustix::fs::{FlockOperation, fcntl_lock};
use rustix::io::{FdFlags, fcntl_setfd};

use crate::place::{RUNNER, Scratch};

const LIMITS: Limits = Limits { seconds: 30, processor_seconds: 20, memory_mib: 512, file_mib: 1, processes: Some(16) };

/// Runs a program in the sandbox. Its text is the inside of `main`.
fn inside(scratch: &Scratch, limits: Limits, arguments: &[String], main: &str) -> Ran {
    ordered(scratch, &Order { limits, way: Way::Count(vec![]) }, arguments, main)
}

fn ordered(scratch: &Scratch, order: &Order, arguments: &[String], main: &str) -> Ran {
    let program = scratch.program("program", &format!("fn main() {{\n{main}\n}}\n"));
    let around = sandbox::around(&program, Path::new(RUNNER), &order.limits);
    let launcher = Launcher { program: RUNNER.into(), folder: scratch.path.clone() };
    launcher.run(around, Path::new(sandbox::PROGRAM), arguments, order).unwrap()
}

fn end(ran: &Ran) -> Option<End> {
    ran.report.as_ref().map(|report| report.end)
}

/// What a program printed that ended well.
fn printed(ran: Ran) -> String {
    assert_eq!(end(&ran), Some(End::Exit(0)), "{}", String::from_utf8_lossy(&ran.err));
    String::from_utf8(ran.out).unwrap()
}

#[test]
fn a_program_sees_nothing_of_the_machine() {
    let main = r#"
        let list = |folder: &str| {
            let mut names: Vec<_> = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
            names.sort();
            names.join(" ")
        };
        println!("{}", list("/"));
        println!("{}", list("/usr"));
        println!("{}", list("/work"));
        println!("{}", std::env::current_dir().unwrap().display());
        let mut variables: Vec<_> = std::env::vars().map(|(name, _)| name).filter(|name| name != "PWD").collect();
        variables.sort();
        println!("{}", variables.join(" "));
        println!("{}", list("/proc").split(' ').filter(|name| name.parse::<u32>().is_ok()).count());"#;
    let out = printed(inside(&Scratch::new("machine"), LIMITS, &[], main));
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[..5], ["dev launcher lib64 proc program usr work", "lib64", "", "/work", "HOME LANG"]);
    // The sandbox's own first process, the launcher and the program.
    assert_eq!(lines[5], "3");
}

#[test]
fn a_program_reaches_no_network() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    let main = r#"
        let port: u16 = std::env::args().nth(1).unwrap().parse().unwrap();
        println!("{}", std::net::TcpStream::connect(("127.0.0.1", port)).is_ok());
        println!("{}", std::net::UdpSocket::bind("0.0.0.0:0").and_then(|socket| socket.connect("192.0.2.1:9")).is_ok());"#;
    assert_eq!(printed(inside(&Scratch::new("network"), LIMITS, &[port], main)), "false\nfalse\n");
}

#[test]
fn a_program_starts_no_other_one() {
    let main = r#"
        for name in ["sh", "/bin/sh", "/usr/bin/env"] {
            println!("{}", std::process::Command::new(name).status().is_ok());
        }
        // Looking is enough. Some commands must not even be tried from inside a sandbox.
        for folder in ["/bin", "/sbin", "/usr/bin", "/usr/sbin", "/usr/libexec", "/usr/local", "/opt"] {
            println!("{}", std::path::Path::new(folder).exists());
        }"#;
    assert_eq!(printed(inside(&Scratch::new("starting"), LIMITS, &[], main)), "false\n".repeat(10));
}

/// The launcher writes its report to a file that is its own standard input. A program that reached it could write there
/// whatever it liked. And whoever starts the runner may have left a folder open, which leads to all others.
#[test]
fn a_program_reaches_no_file_that_was_open_before() {
    let scratch = Scratch::new("open");
    let leaked = File::open(&scratch.path).unwrap();
    fcntl_setfd(&leaked, FdFlags::empty()).unwrap();
    let main = r#"
        let mut files: Vec<_> = std::fs::read_dir("/proc/self/fd").unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        files.sort();
        // The last one is the folder that is being read.
        println!("{}", files.join(" "));
        let mut input = std::mem::ManuallyDrop::new(unsafe { <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(0) });
        println!("{}", std::io::Write::write(&mut *input, b"x").is_ok());"#;
    assert_eq!(printed(inside(&scratch, LIMITS, &[], main)), "0 1 2 3\nfalse\n");
}

#[test]
fn a_program_writes_only_a_little_and_only_in_its_folder() {
    let main = r#"
        for file in ["/x", "/usr/lib64/x", "/program", "/launcher", "/work/x"] {
            println!("{}", std::fs::write(file, "x").is_ok());
        }
        println!("{}", (0..8).all(|n| std::fs::write(format!("/work/{n}"), vec![1; 1 << 18]).is_ok()));"#;
    let out = printed(inside(&Scratch::new("files"), LIMITS, &[], main));
    assert_eq!(out, "false\nfalse\nfalse\nfalse\ntrue\nfalse\n");
}

#[test]
fn a_file_or_an_output_that_grows_too_large_ends_the_program() {
    let too_large = Some(End::Signal(25));
    let file = "std::fs::write(\"/work/x\", vec![1; (1 << 20) + 1]).unwrap();";
    assert_eq!(end(&inside(&Scratch::new("large-file"), LIMITS, &[], file)), too_large);
    let ran = inside(&Scratch::new("large-output"), LIMITS, &[], "loop { println!(\"again and again\") }");
    assert_eq!((end(&ran), ran.out.len()), (too_large, 1 << 20));
}

#[test]
fn a_program_gets_only_so_much_memory_and_so_many_threads() {
    let main = r#"
        println!("{}", Vec::<u8>::new().try_reserve_exact(100 << 20).is_ok());
        println!("{}", Vec::<u8>::new().try_reserve_exact(600 << 20).is_ok());
        let small = || std::thread::Builder::new().stack_size(1 << 16).spawn(|| loop { std::thread::park() });
        println!("{}", (0..100).take_while(|_| small().is_ok()).count() < 16);"#;
    assert_eq!(printed(inside(&Scratch::new("memory"), LIMITS, &[], main)), "true\nfalse\ntrue\n");
}

#[test]
fn a_program_that_aborts_leaves_no_dump() {
    let main = r#"
        let limits = std::fs::read_to_string("/proc/self/limits").unwrap();
        println!("{}", limits.lines().find(|line| line.starts_with("Max core file size")).unwrap());
        std::process::abort();"#;
    let ran = inside(&Scratch::new("dump"), LIMITS, &[], main);
    assert_eq!(end(&ran), Some(End::Signal(6)));
    // With 1, the system makes no dump at all. With 0, it would still hand one to a program that asks for them.
    let limit = String::from_utf8(ran.out).unwrap();
    assert_eq!(limit.split_whitespace().skip(4).take(2).collect::<Vec<_>>(), ["1", "1"]);
}

#[test]
fn time_is_up_on_the_clock_and_on_the_processor() {
    let short = Limits { seconds: 1, ..LIMITS };
    assert_eq!(end(&inside(&Scratch::new("waiting"), short, &[], "loop { std::thread::park() }")), None);
    let short = Limits { processor_seconds: 1, ..LIMITS };
    assert_eq!(end(&inside(&Scratch::new("busy"), short, &[], "loop {}")), Some(End::Signal(24)));
}

/// What comes before the main function is a part of the start, and what the main function does is none.
#[test]
fn a_program_has_started_when_its_main_function_begins() {
    let work = "fn work() { for n in 0..20_000_000 { std::hint::black_box(n); } }";
    let before = r#"
        extern "C" fn before() { work() }
        #[used]
        #[unsafe(link_section = ".init_array")]
        static BEFORE: extern "C" fn() = before;"#;
    let start = |name: &str, main: &str| {
        let begin = Instant::now();
        let order = Order { limits: LIMITS, way: Way::Trace };
        let ran = ordered(&Scratch::new(name), &order, &[], &format!("{work}\n{main}"));
        let whole = begin.elapsed().as_secs_f64() * 1e3;
        let start = ran.report.unwrap().figures["start"];
        assert!(start > 0.0 && start < whole, "{start} ms of {whole} ms");
        start
    };
    let (early, late) = (start("work-before", before), start("work-within", "work();"));
    assert!(early > late, "{early} ms, {late} ms");
}

/// The child keeps a lock on the output for as long as it lives, and it never ends by itself. No other process can come to
/// hold this kind of lock.
#[test]
fn nothing_that_a_program_starts_outlives_it() {
    let main = r#"
        unsafe extern "C" { safe fn fork() -> i32; safe fn setsid() -> i32; safe fn lockf(file: i32, how: i32, length: i64) -> i32; }
        let (ready, mut child) = std::io::pipe().unwrap();
        if fork() == 0 {
            assert!(setsid() > 0 && lockf(1, 2, 0) == 0);
            std::io::Write::write_all(&mut child, b"x").unwrap();
            loop { std::thread::park() }
        }
        std::io::Read::read_exact(&mut &ready, &mut [0]).unwrap();"#;
    let scratch = Scratch::new("child");
    assert_eq!(printed(inside(&scratch, LIMITS, &[], main)), "");
    let out = File::options().append(true).open(scratch.path.join("out")).unwrap();
    assert!(fcntl_lock(&out, FlockOperation::NonBlockingLockExclusive).is_ok());
}
