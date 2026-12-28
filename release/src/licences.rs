//! The licences of what others have written and what is a part of ori.
//!
//! Nearly all of them ask that their text goes along with the program.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;

use crate::{Source, TARGET, command};

/// The package that the program belongs to.
const PROGRAM: &str = "ori_driver";
/// The folder with rustc's own crates below that of the compiler, and what they are called here.
const FRONT_END: (&str, &str) = ("frontend", "rustc's front end");
/// A licence that asks for its text and for nothing that only the crate itself could say.
const APACHE: &str = "Apache-2.0";
/// How the names of files begin in which a licence stands.
const NAMES: [&str; 5] = ["license", "licence", "copying", "copyright", "notice"];

/// What Cargo says of the crates.
#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
    resolve: Resolve,
}

#[derive(Deserialize)]
struct Package {
    id: String,
    name: String,
    version: String,
    license: Option<String>,
    /// Where it was loaded from. What lies in this repository has none.
    source: Option<String>,
    manifest_path: PathBuf,
}

#[derive(Deserialize)]
struct Resolve {
    nodes: Vec<Node>,
}

/// What a package is linked with.
#[derive(Deserialize)]
struct Node {
    id: String,
    deps: Vec<Dependency>,
}

#[derive(Deserialize)]
struct Dependency {
    pkg: String,
    dep_kinds: Vec<Kind>,
}

/// It has no name if the crate is needed when the program runs, and not only to build or test it.
#[derive(Deserialize)]
struct Kind {
    kind: Option<String>,
}

/// Every licence text once, with the names of all that it belongs to.
#[derive(Default)]
struct Texts(BTreeMap<String, Text>);

struct Text {
    belongs_to: BTreeSet<String>,
    text: String,
}

/// The licences of all crates from elsewhere, and of rustc's front end.
pub fn of_others(source: &Source) -> Result<String> {
    let mut cargo = Command::new("cargo");
    cargo
        .args(["metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET])
        .current_dir(&source.compiler);
    let metadata =
        serde_json::from_str(&command::output(&mut cargo)?).context("cannot read what cargo says of the crates")?;
    let apache = read(&source.texts.join("LICENSE-APACHE"))?;

    let mut texts = Texts::default();
    let (folder, name) = FRONT_END;
    ensure!(texts.add_all(name, &source.compiler.join(folder))?, "{name} has no licence beside it");
    for package in linked(&metadata, PROGRAM)?.into_iter().filter(|package| package.source.is_some()) {
        texts.add_package(package, &apache)?;
    }
    Ok(texts.show())
}

/// The licences of Rust's own library, as they come with Rust.
pub fn of_the_library(compiler: &Path) -> Result<PathBuf> {
    let folder = command::output(Command::new("rustc").args(["--print", "sysroot"]).current_dir(compiler))?;
    Ok(Path::new(folder.trim_end()).join("share/doc/rust/COPYRIGHT-library.html"))
}

/// A package and all that is linked with it.
fn linked<'m>(metadata: &'m Metadata, name: &str) -> Result<Vec<&'m Package>> {
    let packages: BTreeMap<&str, &Package> = metadata.packages.iter().map(|package| (&*package.id, package)).collect();
    let nodes: BTreeMap<&str, &Node> = metadata.resolve.nodes.iter().map(|node| (&*node.id, node)).collect();
    let first = metadata.packages.iter().find(|package| package.name == name);
    let mut left = vec![&*first.with_context(|| format!("there is no package {name}"))?.id];
    let mut found = BTreeSet::new();
    while let Some(id) = left.pop() {
        if found.insert(id) {
            let deps = nodes.get(id).with_context(|| format!("cargo does not say what {id} needs"))?.deps.iter();
            left.extend(deps.filter(|dep| dep.dep_kinds.iter().any(|kind| kind.kind.is_none())).map(|dep| &*dep.pkg));
        }
    }
    found.into_iter().map(|id| packages.get(id).copied().with_context(|| format!("cargo does not know {id}"))).collect()
}

impl Texts {
    fn add_package(&mut self, package: &Package, apache: &str) -> Result<()> {
        let Package { name, version, license, manifest_path, .. } = package;
        let folder = manifest_path.parent().with_context(|| format!("{name} lies nowhere"))?;
        let license = license.as_deref().unwrap_or("no licence");
        match self.add_all(&format!("{name} {version}"), folder)? {
            true => {}
            false if license.split(" OR ").flat_map(|one| one.split('/')).any(|one| one.trim() == APACHE) => {
                self.add(&format!("{name} {version}"), apache.to_string());
            }
            false => bail!("{name} {version} says {license}, but brings no text of it"),
        }
        Ok(())
    }

    /// Adds everything in a folder that looks like a licence, and says whether there was anything. What a crate has taken over
    /// from others often lies further down, with a licence of its own.
    fn add_all(&mut self, name: &str, folder: &Path) -> Result<bool> {
        let mut any = false;
        let entries = fs::read_dir(folder).with_context(|| format!("cannot look into {}", folder.display()))?;
        for entry in entries {
            let path = entry?.path();
            if path.is_dir() {
                any |= self.add_all(name, &path)?;
            } else if is_licence(&path) {
                self.add(name, read(&path)?);
                any = true;
            }
        }
        Ok(any)
    }

    /// Many crates have the same text, but not all of them break its lines in the same places.
    fn add(&mut self, name: &str, text: String) {
        let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let text = self.0.entry(words).or_insert(Text { belongs_to: BTreeSet::new(), text });
        text.belongs_to.insert(name.to_string());
    }

    fn show(self) -> String {
        let mut texts: Vec<Text> = self.0.into_values().collect();
        texts.sort_by(|a, b| a.belongs_to.cmp(&b.belongs_to));
        let mut shown = "What others have written is a part of ori too. These are the licences of it, each with the names of what it\n\
             belongs to. Those of Rust's own library stand in rust-library.html.\n"
            .to_string();
        for Text { belongs_to, text } in texts {
            let names = belongs_to.into_iter().collect::<Vec<_>>().join(", ");
            shown += &format!("\n{}\n{names}\n\n{}\n", "=".repeat(100), text.trim_matches('\n'));
        }
        shown
    }
}

fn is_licence(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    path.extension().is_none_or(|kind| kind != "rs")
        && NAMES.iter().any(|begins| name.trim_start_matches("un").starts_with(begins))
}

/// Not everybody writes names in UTF-8.
fn read(path: &Path) -> Result<String> {
    let held = fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    Ok(String::from_utf8_lossy(&held).into_owned())
}
