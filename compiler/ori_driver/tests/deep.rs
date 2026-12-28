//! Code that comes in long rows or lies deeply inside other code. ori goes further with it than rustc, which runs out of
//! stack, and twice as much of it takes no more than about twice the work.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

mod support;

use std::path::PathBuf;
use std::process::Command;

use perf_event::Builder;
use perf_event::events::Hardware;
use support::{Folder, Seen, ori, root, run, text};

/// A function that has the same thing in it many times.
struct Shape {
    name: &'static str,
    /// How many times. Where one thing lies inside the other, that is more than rustc has enough stack for.
    count: i64,
    /// How many times the work may grow when there is twice as much. For labels it is more than twice, since the front end
    /// compares the label of each jump with all those around it.
    growth: f64,
    /// The body of a function with a parameter `x`.
    body: fn(count: i64) -> String,
    /// What the function gives.
    result: fn(count: i64, x: i64) -> i64,
}

const SHAPES: [Shape; 15] = [
    Shape {
        name: "returns",
        count: 32_768,
        growth: 2.2,
        body: |count| each(count, |i| format!("if x == {i} {{ return {i} + 1; }}\n")) + "0",
        result: |count, x| if (0..count).contains(&x) { x + 1 } else { 0 },
    },
    Shape {
        name: "breaks",
        count: 16_384,
        growth: 2.2,
        body: |count| {
            let breaks = each(count, |i| format!("if y == {i} {{ break; }}\n"));
            format!("let mut y = x;\nloop {{\n{breaks}y += 1;\nif y > {count} {{ break; }}\n}}\ny")
        },
        result: |count, x| if x < count { x.max(0) } else { x + 1 },
    },
    Shape {
        name: "continues",
        count: 16_384,
        growth: 2.2,
        body: |count| {
            let continues = each(count, |i| format!("if y == {i} {{ continue; }}\n"));
            format!("let mut y = x;\nloop {{\ny += 1;\n{continues}break;\n}}\ny")
        },
        result: |count, x| if (-1..count).contains(&x) { count } else { x + 1 },
    },
    Shape {
        name: "elses",
        count: 8_192,
        growth: 2.2,
        body: |count| each(count, |i| format!("if x == {i} {{ {i} + 1 }} else ")) + "{ 0 }",
        result: |count, x| if (0..count).contains(&x) { x + 1 } else { 0 },
    },
    Shape {
        name: "conditions",
        count: 8_192,
        growth: 2.2,
        body: |count| format!("if {}x != -1 {{ 1 }} else {{ 0 }}", each(count, |i| format!("x != {i} && "))),
        result: |count, x| i64::from(!(-1..count).contains(&x)),
    },
    Shape {
        name: "alternatives",
        count: 8_192,
        growth: 2.2,
        body: |count| format!("if {}x == -1 {{ 1 }} else {{ 0 }}", each(count, |i| format!("x == {i} || "))),
        result: |count, x| i64::from((-1..count).contains(&x)),
    },
    Shape {
        name: "operators",
        count: 4_096,
        growth: 2.2,
        body: |count| each(count, |i| format!("(x & {i}) ^ ")) + "x",
        result: |count, x| (0..count).fold(x, |result, i| result ^ (x & i)),
    },
    Shape {
        name: "nested-operators",
        count: 4_096,
        growth: 2.2,
        body: |count| each(count, |i| format!("(x & {i}) ^ (")) + "x" + &each(count, |_| ")".into()),
        result: |count, x| (0..count).fold(x, |result, i| result ^ (x & i)),
    },
    Shape {
        name: "branches",
        count: 1_600,
        growth: 2.2,
        body: |count| {
            let begin = each(count, |i| format!("if x > {i} {{\n"));
            format!("let mut y = x;\n{begin}{}y", each(count, |_| "y += 1; }\n".into()))
        },
        result: |count, x| x + x.clamp(0, count),
    },
    Shape {
        name: "labels",
        count: 1_600,
        growth: 3.0,
        body: |count| {
            let begin = each(count, |i| format!("'l{i}: {{\n"));
            let breaks = each(count, |i| format!("if x == {i} {{ break 'l{i}; }}\n"));
            format!("let mut y = x;\n{begin}{breaks}{}y", each(count, |_| "y += 1; }\n".into()))
        },
        result: |count, x| if (0..count).contains(&x) { 2 * x } else { x + count },
    },
    Shape {
        name: "loops",
        count: 1_600,
        growth: 2.2,
        body: |count| {
            let end = each(count, |_| "y += 1; if y > 3 { break; } }\n".into());
            format!("let mut y = x;\n{}{end}y", each(count, |_| "loop {\n".into()))
        },
        result: |count, x| (x + 1).max(4) + count - 1,
    },
    // Many variables that are all needed until the end, and as many ways to leave before that.
    Shape {
        name: "variables",
        count: 4_096,
        growth: 2.2,
        body: |count| {
            let variables = each(count, |i| format!("let mut v{i} = x ^ {i};\n"));
            let returns = each(count, |i| format!("if x == {i} {{ return v{i} + 1; }}\n"));
            format!("{variables}{returns}let mut y = 0;\n{}y", each(count, |i| format!("y ^= v{i};\n")))
        },
        result: |count, x| if (0..count).contains(&x) { 1 } else { (0..count).fold(0, |y, i| y ^ x ^ i) },
    },
    // A few variables, and many branches that each change one of them.
    Shape {
        name: "changes",
        count: 8_192,
        growth: 2.2,
        body: |count| {
            with_variables(
                A_DOZEN,
                &(each(count, |i| format!("if x == {i} {{ v{} += 1; }} else ", i % A_DOZEN)) + "{}"),
            )
        },
        result: |count, x| all_variables(A_DOZEN, x, |i| i64::from((0..count).contains(&x) && x % A_DOZEN == i)),
    },
    Shape {
        name: "ways-out",
        count: 8_192,
        growth: 2.2,
        body: |count| {
            let ways = each(count, |i| format!("if x == {i} {{ break 'block; }}\nv{} += 1;\n", i % A_DOZEN));
            with_variables(A_DOZEN, &format!("'block: {{\n{ways}}}"))
        },
        result: |count, x| {
            let changes = if (0..count).contains(&x) { x } else { count };
            all_variables(A_DOZEN, x, |i| (changes + A_DOZEN - 1 - i) / A_DOZEN)
        },
    },
    // Where the ways meet, each of the variables can come from any of them.
    Shape {
        name: "changed-variables",
        count: 1_024,
        growth: 4.4,
        body: |count| with_variables(count, &(each(count, |i| format!("if x == {i} {{ v{i} += 1; }} else ")) + "{}")),
        result: |count, x| all_variables(count, x, |i| i64::from(x == i)),
    },
];

const A_DOZEN: i64 = 12;

fn each(count: i64, one: impl Fn(i64) -> String) -> String {
    (0..count).map(one).collect()
}

/// Some code that changes variables, and then a number that depends on all of them.
fn with_variables(count: i64, code: &str) -> String {
    let variables = each(count, |i| format!("let mut v{i} = x ^ {i};\n"));
    format!("{variables}{code}\nlet mut y = 0;\n{}y", each(count, |i| format!("y ^= v{i};\n")))
}

/// What that number is when each variable has grown by so much.
fn all_variables(count: i64, x: i64, growth: impl Fn(i64) -> i64) -> i64 {
    (0..count).fold(0, |y, i| y ^ ((x ^ i) + growth(i)))
}

/// Numbers for which the function goes different ways.
fn arguments(count: i64) -> [i64; 8] {
    [-2, -1, 0, 1, count / 2, count - 1, count, count + 1]
}

/// Writes a program that calls the function with all of its arguments and shows what it gives.
fn write(folder: &Folder, shape: &Shape, count: i64) -> PathBuf {
    let shared = root().join("compiler/ori_driver/tests/programs/shared/mod.rs");
    let calls = arguments(count).map(|x| format!("shared::show(f({x}) as i64);\n")).concat();
    let body = (shape.body)(count);
    let program = format!(
        "#![no_std]\n#![no_main]\n#[path = {shared:?}]\nmod shared;\n\nfn f(x: i32) -> i32 {{\n{body}\n}}\n\n\
         #[unsafe(no_mangle)]\nextern \"C\" fn main() -> i32 {{\n{calls}0\n}}\n"
    );
    let path = folder.file(&format!("{}-{count}.rs", shape.name));
    std::fs::write(&path, program).unwrap();
    path
}

/// Does something with each shape, all at the same time.
fn for_each_shape(check: impl Fn(&Shape) + Sync) {
    std::thread::scope(|scope| {
        for shape in &SHAPES {
            let check = &check;
            std::thread::Builder::new().name(shape.name.into()).spawn_scoped(scope, move || check(shape)).unwrap();
        }
    });
}

#[test]
fn deep_code_does_what_it_says() {
    let folder = Folder::new("deep");
    for_each_shape(|shape| {
        let source = write(&folder, shape, shape.count);
        let program = source.with_extension("");
        let output = ori().arg("-o").arg(&program).arg(&source).output().unwrap();
        assert!(output.status.success(), "{}", text(&output));
        let expected = arguments(shape.count).map(|x| format!("{} ", (shape.result)(shape.count, x))).concat();
        assert_eq!(run(&program), Ok(Seen { status: Some(0), printed: expected.into_bytes() }));
    });
}

/// How many instructions the processor needs to compile the function.
fn work(folder: &Folder, shape: &Shape, count: i64) -> u64 {
    let source = write(folder, shape, count);
    let mut compiler = ori();
    compiler.args(["--jobs-frontend", "1", "--emit", "obj", "--out-dir"]).arg(folder.file("")).arg(source);
    counted(compiler)
}

fn counted(mut command: Command) -> u64 {
    // The counter belongs to this thread, and goes on to what it starts.
    let counter = Builder::new(Hardware::INSTRUCTIONS).inherit(true).enable_on_exec(true).build();
    let mut counter = counter.expect("the processor counts instructions, and the system lets this user ask for them");
    let output = command.output().unwrap();
    assert!(output.status.success(), "{}", text(&output));
    let counted = counter.read_count_and_time().unwrap();
    assert_eq!(counted.time_running, counted.time_enabled, "the processor had to count for too many at once");
    counted.count
}

#[test]
#[ignore = "counts the processor's instructions, which not every system lets everybody do"]
fn twice_as_much_code_takes_about_twice_the_work() {
    let folder = Folder::new("deep-work");
    for_each_shape(|shape| {
        let [once, twice] = [shape.count / 8, shape.count / 4].map(|count| work(&folder, shape, count));
        let growth = twice as f64 / once as f64;
        assert!(growth < shape.growth, "{}: from {once} to {twice} instructions, {growth:.2} times", shape.name);
    });
}
