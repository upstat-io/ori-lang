//! The programs that ori is trained with are right: what they check in themselves holds, and rustc accepts the crates that
//! are made of them.

use std::path::Path;

use ori_dist::Recipe;
use ori_dist::training::Crates;

#[path = "../training/whole/containers.rs"]
mod containers;
#[path = "../training/whole/events.rs"]
mod events;
#[path = "../training/whole/expressions.rs"]
mod expressions;
#[path = "../training/whole/matrices.rs"]
mod matrices;
#[path = "../training/numbers/numbers.rs"]
#[expect(clippy::manual_is_multiple_of, clippy::manual_rotate, reason = "ori has no functions of `core` yet")]
#[expect(clippy::too_many_arguments, reason = "there are to be more than registers")]
mod numbers;
#[path = "../training/whole/texts.rs"]
mod texts;
#[path = "../training/whole/warehouse.rs"]
mod warehouse;
#[path = "../training/whole/workers.rs"]
mod workers;

#[test]
fn every_program_comes_to_its_end() {
    // This one writes past the output of the test, so it is only compiled.
    let _ = numbers::main;
    containers::main();
    events::main();
    expressions::main();
    matrices::main();
    texts::main();
    warehouse::main();
    workers::main();
}

#[test]
fn rustc_accepts_every_crate() {
    let words = |line: &str| line.split(' ').map(str::to_string).collect::<Vec<String>>();
    let recipe = Recipe {
        arguments: words("--edition 2024 -C panic=abort"),
        ways: vec![words("--emit=metadata --cap-lints=allow")],
        ..Recipe::ori()
    };
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.local/compiler-tests/dist/crates");
    Crates::write(&recipe.training, &folder).unwrap().build(Path::new("rustc"), &recipe, None).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn no_program_is_forgotten_here() {
    let list = |folder: &Path| -> Vec<std::path::PathBuf> {
        std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()).collect()
    };
    let training = Recipe::ori().training;
    let programs: Vec<_> = list(&training).iter().flat_map(|kind| list(kind)).collect();
    assert!(!programs.is_empty());
    for program in programs {
        let line = format!("#[path = \"../training/{}\"]", program.strip_prefix(&training).unwrap().display());
        assert!(include_str!("training.rs").contains(&line), "{line} is missing");
    }
}
