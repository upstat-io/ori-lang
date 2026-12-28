//! What has to hold for the files of this repository that no compiler reads.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

use std::fs;
use std::path::Path;

use ori_release::Source;

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Every workflow with its name.
fn workflows() -> Vec<(String, String)> {
    let folder = Source::here().unwrap().texts.join(".github/workflows");
    let files = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
    files.map(|path| (path.file_name().unwrap().to_string_lossy().into_owned(), read(&path))).collect()
}

/// By itself a workflow can read what everybody can read. A part of it that needs more says so.
#[test]
fn a_workflow_has_only_the_rights_that_it_needs() {
    for (name, text) in workflows() {
        let (top, _) = text.split_once("\njobs:\n").unwrap();
        assert!(top.contains("\npermissions: {}\n") || top.contains("\npermissions:\n  contents: read\n\n"), "{name}");
        assert!(!text.contains("pull_request_target"), "{name} gives the rights of this repository to strangers");
        let (gets, forgets) =
            (text.matches("uses: actions/checkout@").count(), text.matches("persist-credentials: false").count());
        assert_eq!(gets, forgets, "{name} leaves its token where every later step can read it");
    }
}

/// A name such as `v7` can be moved to something else at any time.
#[test]
fn what_others_have_written_is_pinned() {
    let is_sum = |text: &str, digits: usize| text.len() == digits && text.bytes().all(|byte| byte.is_ascii_hexdigit());
    let mut found = 0;
    for (name, text) in workflows() {
        for line in text.lines().map(|line| line.trim_start().trim_start_matches("- ")) {
            if let Some(action) = line.strip_prefix("uses: ") {
                let (commit, version) = action.split_once('@').unwrap().1.split_once(" # ").expect(line);
                assert!(is_sum(commit, 40) && version.starts_with('v'), "{name}: {line}");
                found += 1;
            } else if let Some(image) = line.strip_prefix("container: ") {
                assert!(is_sum(image.split_once("@sha256:").expect(line).1, 64), "{name}: {line}");
                found += 1;
            }
        }
    }
    assert!(found > 0);
}

/// The name of a branch can hold a command. As the value of a variable it stays a name.
#[test]
fn nothing_from_outside_is_put_into_a_command() {
    for (name, text) in workflows() {
        for line in text.lines().filter(|line| line.contains("${{")) {
            let key =
                line.split("${{").next().unwrap().trim_start().trim_start_matches("- ").split(':').next().unwrap();
            assert!(!key.is_empty() && key != "run" && !key.contains(' '), "{name}: {line}");
        }
    }
}

#[test]
fn everything_names_the_same_release_of_rust() {
    let Source { texts, compiler } = Source::here().unwrap();
    let after = |text: &str, begins: &str| -> String {
        text.split_once(begins)
            .expect(begins)
            .1
            .split(|c: char| !(c.is_ascii_digit() || c == '.'))
            .next()
            .unwrap()
            .to_string()
    };
    let front_end = after(&read(&compiler.join(".cargo/config.toml")), "CFG_RELEASE = \"");
    assert_eq!(after(&read(&texts.join("rust-toolchain.toml")), "channel = \""), front_end);
    let readme = read(&texts.join("README.md"));
    assert_eq!(after(&readme, "rustup toolchain install "), front_end);
    assert_eq!(after(&readme, "the libraries of Rust "), front_end);
}

/// Links to other websites are not looked at, since that needs a network.
#[test]
fn every_file_and_folder_that_a_text_names_is_there() {
    let Source { texts, compiler } = Source::here().unwrap();
    for name in ["README.md", "CONTRIBUTING.md", "SECURITY.md"] {
        let text = read(&texts.join(name));
        let links = text.split("](").skip(1).map(|rest| rest.split(')').next().unwrap());
        let folders = text.lines().filter_map(|line| line.strip_prefix("| `")?.split('`').next());
        for named in links.filter(|link| !link.contains("://")).chain(folders) {
            assert!(texts.join(named).exists() || compiler.join("..").join(named).exists(), "{name} names {named}");
        }
    }
}
