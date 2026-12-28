//! However many threads there are, the result is the same.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

use std::path::{Path, PathBuf};

mod support;

use support::{Folder, for_each, ori, root, sources, text};

/// Writes one crate with every benchmark program as a module, each in a file of its own.
fn everything(folder: &Folder) -> PathBuf {
    let own = root().join("benchmarks/own");
    let (mut modules, mut calls) = (String::new(), String::new());
    for (at, source) in sources(&own).iter().enumerate() {
        let program = std::fs::read_to_string(source).unwrap();
        let module = program
            .replace("#![no_std]\n", "")
            .replace("#![no_main]\n", "")
            .replace("mod shared;\n", "use crate::shared;\n")
            .replace("#[unsafe(no_mangle)]\n", "")
            .replace("extern \"C\" fn main()", "pub fn main()");
        std::fs::write(folder.file(&format!("program{at}.rs")), module).unwrap();
        modules.push_str(&format!("mod program{at};\n"));
        calls.push_str(&format!("    failed += program{at}::main();\n"));
    }
    let shared = own.join("shared/mod.rs");
    let text = format!(
        "#![no_std]\n#![no_main]\n#![allow(dead_code)]\n\n#[path = {shared:?}]\nmod shared;\n{modules}\n\
         #[unsafe(no_mangle)]\nextern \"C\" fn main() -> i32 {{\n    let mut failed = 0;\n{calls}    failed\n}}\n"
    );
    let path = folder.file("everything.rs");
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn a_program_is_the_same_with_any_number_of_threads() {
    let folder = Folder::new("same-bytes");
    let source = everything(&folder);
    let build = |threads: &str| {
        // Each in a folder of its own, since the object file and the graphs lie beside the program.
        let program = folder.file(threads).join("program");
        std::fs::create_dir(folder.file(threads)).unwrap();
        let output = ori()
            .args(["--jobs-frontend", threads, "-C", "save-temps", "-o"])
            .arg(&program)
            .arg(&source)
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", text(&output));
        [program.clone(), program.with_extension("graph")].map(|file| std::fs::read(file).unwrap())
    };
    let one = build("1");
    assert!(one[0].len() > 100_000, "the program is too small to keep many threads busy");
    for threads in ["2", "7", "16"] {
        for (name, (one, many)) in ["program", "graphs"].iter().zip(one.iter().zip(build(threads))) {
            assert!(*one == many, "the {name} made by one thread and by {threads} are not the same");
        }
    }
}

#[test]
fn messages_come_in_the_same_order_with_any_number_of_threads() {
    let sources = sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/mistakes"));
    assert!(!sources.is_empty());
    let folder = Folder::new("same-messages");
    for_each(&sources, |source| {
        let messages = |threads: &str| {
            let output =
                ori().args(["--jobs-frontend", threads, "--out-dir"]).arg(folder.file("")).arg(source).output();
            text(&output.unwrap())
        };
        let (one, many) = (messages("1"), messages("8"));
        if one == many { Ok(()) } else { Err(format!("\n===== one thread =====\n{one}\n===== eight =====\n{many}")) }
    });
}
