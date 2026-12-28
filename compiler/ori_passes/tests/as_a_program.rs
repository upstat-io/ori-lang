//! A pass does the same whether it is built into a compiler or runs as a program of its own.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

use std::path::PathBuf;
use std::process::{Command, Output};

use ori_graph::{Graph, Item, ItemKind, Module};
use ori_passes::{PASSES, Sequence};
use ori_samples::{Random, VARIABLES, to_graph};

/// A folder in this project's scratch folder that is removed at the end.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.local/passes-tests");
        let folder = folder.join(format!("{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// Runs the program in this folder.
    fn passes(&self, arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ori_passes")).args(arguments).current_dir(&self.0).output().unwrap()
    }

    /// What the program says about what it cannot do.
    fn refusal(&self, arguments: &[&str]) -> String {
        let output = self.passes(arguments);
        assert_eq!(output.status.code(), Some(1), "{arguments:?}");
        assert!(!self.file("after.graph").exists(), "{arguments:?}");
        String::from_utf8(output.stderr).unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        #[expect(clippy::let_underscore_must_use, reason = "it is scratch, and the next run has a folder of its own")]
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn module(graphs: impl IntoIterator<Item = Graph>) -> Module {
    let mut module = Module::default();
    for (at, graph) in graphs.into_iter().enumerate() {
        let (path, symbol) = (format!("krate::f{at}"), format!("f{at}"));
        module.add(Item { kind: ItemKind::Function, path: &path, symbol: &symbol, exported: at == 0 }, &graph.view());
    }
    module
}

#[test]
fn each_pass_gives_the_same_built_in_and_as_a_program() {
    let folder = Folder::new("same");
    let mut random = Random::default();
    let before = module((0..200).map(|_| to_graph(&random.program(VARIABLES))));
    before.save(&folder.file("before.graph")).unwrap();
    for pass in PASSES {
        let mut built_in = Sequence::new(&[pass.name]).unwrap();
        let (graphs, mut after) = (before.view(), Module::default());
        (0..graphs.len()).for_each(|at| after.add(graphs.item(at), &built_in.run(&graphs.graph(at))));
        assert_ne!(before, after, "{} has nothing to do", pass.name);
        let mut expected = vec![];
        after.write(&mut expected).unwrap();

        let output = folder.passes(&["before.graph", "after.graph", pass.name]);
        assert!(output.status.success(), "{}: {}", pass.name, String::from_utf8_lossy(&output.stderr));
        let written = std::fs::read(folder.file("after.graph")).unwrap();
        assert!(written == expected, "{} gives something else as a program of its own", pass.name);
    }
}

#[test]
fn what_it_cannot_do_is_said() {
    let folder = Folder::new("refused");
    let good = to_graph(&Random::default().program(VARIABLES));
    module([good.clone()]).save(&folder.file("good.graph")).unwrap();
    // A function gives its result and then the state, not the other way round.
    let mut broken = good;
    broken.result.swap(0, 1);
    module([broken]).save(&folder.file("broken.graph")).unwrap();
    std::fs::write(folder.file("other.graph"), "something else").unwrap();

    assert!(folder.refusal(&["good.graph"]).contains("a file to read, one to write"));
    let unknown = folder.refusal(&["good.graph", "after.graph", "prune", "fold"]);
    assert!(unknown.contains("there is no pass `fold`, only `prune`, which removes"), "{unknown}");
    let broken = folder.refusal(&["broken.graph", "after.graph", "prune"]);
    assert!(broken.contains("the graph of `krate::f0` breaks a rule"), "{broken}");
    let other = folder.refusal(&["other.graph", "after.graph", "prune"]);
    assert_eq!(other, "error: `other.graph` cannot be used: it is not a graph file\n");
}
