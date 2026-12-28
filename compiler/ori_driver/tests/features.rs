//! A program is made of the same code as under rustc: every `cfg` is true for the same things.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

mod support;

use std::process::Command;

use support::text;

/// Both compilers are asked with each of these.
const ARGUMENTS: &[&[&str]] = &[
    &[],
    &["-O"],
    &["-C", "opt-level=s", "-C", "debug-assertions=on"],
    &["-C", "overflow-checks=off"],
    &["-C", "panic=abort"],
    &["-C", "relocation-model=static"],
    &["-C", "target-cpu=x86-64"],
    &["-C", "target-feature=+avx2,+bmi2"],
    &["-C", "target-feature=+avx512f,-sse4.2"],
    &["-C", "target-feature=-fxsr"],
    &["-C", "target-feature=-avx,+avx,-avx"],
    &["-C", "target-feature=+crt-static"],
    &["-C", "target-feature=+unheard-of"],
    &["--cfg", "own", "--cfg", "key=\"value\"", "--cfg", "key=\"other\""],
];

#[test]
fn the_configuration_is_the_same() {
    // Without the variable both leave out what is not stable.
    for unstable in ["1", "0"] {
        for arguments in ARGUMENTS {
            let ask = |mut compiler: Command| {
                compiler.env("RUSTC_BOOTSTRAP", unstable).args(["--print", "cfg"]).args(*arguments);
                text(&compiler.output().unwrap())
            };
            let mut rustc = Command::new("rustc");
            rustc.arg("+1.99.1");
            let (ours, theirs) = (ask(Command::new(env!("CARGO_BIN_EXE_ori"))), ask(rustc));
            assert!(theirs.contains("target_arch"), "{theirs}");
            assert_eq!(ours, theirs, "with {arguments:?}, RUSTC_BOOTSTRAP={unstable}");
        }
    }
}
