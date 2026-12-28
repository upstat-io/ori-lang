//! What memory ori takes.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

mod support;

use std::process::Command;

use support::{Folder, ori, root, rustc, text};

#[test]
fn all_threads_share_one_pool() {
    // The allocator tells at the end which settings it goes by.
    let said = text(&ori().arg("--version").env("_RJEM_MALLOC_CONF", "stats_print:true").output().unwrap());
    assert!(said.contains("Global variable malloc_conf: \"narenas:1\"\n"), "{said}");
    assert!(said.contains("opt.narenas: 1\n"), "{said}");
}

#[test]
fn a_small_program_takes_less_memory_than_with_rustc() {
    let folder = Folder::new("memory");
    let source = root().join("compiler/ori_driver/tests/programs/numbers.rs");
    let most = |mut compiler: Command| -> u32 {
        compiler.args(["-Z", "time-passes", "-o"]).arg(folder.file("program")).arg(&source);
        let output = compiler.output().unwrap();
        let said = text(&output);
        assert!(output.status.success(), "{said}");
        // Each step tells at its end how many MB there were before it and are now.
        let of_steps =
            said.lines().filter_map(|line| line.split_once("-> ")?.1.split_once("MB")?.0.trim().parse().ok());
        of_steps.max().unwrap()
    };
    let (by_ori, by_rustc) = (most(ori()), most(rustc()));
    assert!(by_ori < by_rustc, "{by_ori} MB with ori, {by_rustc} MB with rustc");
}
