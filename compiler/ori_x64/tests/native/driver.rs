//! Compiles graphs, links them with a driver written in C, and reads what each run did.

use std::fmt::Write;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use ori_graph::Graph;
use ori_link::Functions;
use ori_x64::{Generator, Reg, Registers};

/// What one run did: the numbers it logged and how it ended.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Seen {
    pub logged: Vec<u32>,
    pub end: End,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    /// The whole register. Which part of it counts follows from the type.
    Result(u64),
    Exit,
    /// It was ended by this signal.
    Signal(u32),
}

/// The number of the signal for an illegal instruction.
pub const ILLEGAL: u32 = 4;

/// The sets of registers to compile with: all of them, one of each kind, one kind alone, and none.
pub fn register_sets() -> Vec<(&'static str, Registers)> {
    vec![
        ("all", Registers::default()),
        ("two", Registers { lost: [Reg::RSI].into(), kept: [Reg::R12].into() }),
        ("three-lost", Registers { lost: [Reg::R8, Reg::RDI, Reg::R9].into(), kept: [].into() }),
        ("two-kept", Registers { lost: [].into(), kept: [Reg::RBP, Reg::R13].into() }),
        ("none", Registers { lost: [].into(), kept: [].into() }),
    ]
}

/// Runs functions, each run given by the number of its function and the arguments. `name` is the name of the folder.
pub fn run(name: &str, graphs: &[Graph], runs: &[(usize, Vec<u64>)], registers: &Registers) -> Vec<Seen> {
    let (mut generator, mut functions) = (Generator::new(*registers), Functions::default());
    for (at, graph) in graphs.iter().enumerate() {
        let graph = graph.view();
        let code = generator.compile(&graph);
        let calls = code.calls.iter().map(|(at, called)| (*at, graph.text_of(*called)));
        functions.add(&format!("f{at}"), true, code.bytes, calls);
    }
    let mut table = String::from("#include <stdint.h>\nstruct run { void *function; uint64_t arguments[8]; };\n");
    for at in 0..graphs.len() {
        writeln!(table, "extern void f{at}(void);").unwrap();
    }
    table.push_str("const struct run runs[] = {\n");
    for (function, arguments) in runs {
        let arguments: Vec<String> = arguments.iter().map(|a| format!("{a}u")).collect();
        writeln!(table, "{{f{function}, {{{}}}}},", arguments.join(", ")).unwrap();
    }
    writeln!(table, "}};\nconst unsigned long run_count = {};", runs.len()).unwrap();

    let sources = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let folder = sources.join("../../.local/compiler-tests").join(format!("x64-{name}"));
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("functions.o"), ori_link::object(&functions, "", false)).unwrap();
    fs::write(folder.join("runs.c"), table).unwrap();
    let mut cc = Command::new("cc");
    cc.args([
        "-O1",
        "-fno-builtin",
        "-fno-omit-frame-pointer",
        "-Wno-attributes",
        "-o",
        "run",
        "runs.c",
        "functions.o",
    ]);
    let output = cc.arg(sources.join("tests/native/driver.c")).current_dir(&folder).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let output = Command::new(folder.join("run")).output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success(), "the driver ended with {}, having said\n{text}", output.status);
    let seen: Vec<Seen> = text.lines().map(read).collect();
    assert_eq!(seen.len(), runs.len(), "every run says how it ended");
    fs::remove_dir_all(&folder).unwrap();
    seen
}

fn read(line: &str) -> Seen {
    let words: Vec<&str> = line.split_whitespace().collect();
    let logged = words.iter().map_while(|word| word.parse().ok()).collect::<Vec<u32>>();
    let end = match words[logged.len()..] {
        ["result", number] => End::Result(number.parse().unwrap()),
        ["exit"] => End::Exit,
        ["signal", number] => End::Signal(number.parse().unwrap()),
        _ => panic!("a function did not keep to the convention: {line}"),
    };
    Seen { logged, end }
}
