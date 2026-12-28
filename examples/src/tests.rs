//! What the list says of the examples holds, with ori as with rustc.

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::list::{self, Example, List};
use crate::ori::{Built, Ori};
use crate::scratch::Scratch;
use crate::{EDITION, FOR_RUSTC, is_without_std, make};

/// How many characters of code a phone shows side by side.
const PHONE: usize = 42;

/// Builds a program with rustc, in the way that the website tells everybody.
fn rustc(folder: &Path, name: &str) -> Result<Built> {
    let mut text = fs::read_to_string(list::source(name))?;
    if is_without_std(&text) {
        text = text + "\n" + FOR_RUSTC.adds;
    }
    fs::write(folder.join(name).with_extension("rs"), text)?;
    let line = format!("{} {name}.rs", FOR_RUSTC.command);
    let output =
        Command::new("/bin/sh").args(["-c", &line]).current_dir(folder).output().context("there is no shell")?;
    Built::of(output, folder.join(name))
}

/// What a compiler says of a mistake, without the end, which counts the mistakes and says where to read more.
fn explained(says: &str) -> &str {
    says.split_once("\n\nerror: aborting").map_or(says, |(explained, _)| explained)
}

/// The blocks of code in a Markdown text that say to be in this language.
fn blocks<'t>(text: &'t str, language: &str) -> Vec<&'t str> {
    let begins = format!("```{language}\n");
    text.split(&begins).skip(1).filter_map(|rest| rest.split_once("```")).map(|(block, _)| block).collect()
}

/// Fails if an example does something else with rustc than the list says, or if rustc explains a mistake in other words
/// than ori.
fn compare(ori: &Ori, folder: &Path, example: &Example) -> Result<()> {
    match (rustc(folder, &example.name)?, &example.wrong) {
        (Built::Program(program), None) => {
            let ended = program.run()?;
            assert_eq!(ended.prints, example.prints);
            // Which signal stops a program is up to the compiler.
            assert_eq!(ended.status.unwrap_or(-1), example.ends.max(-1));
        }
        (Built::Refused(says), Some(_)) => {
            let Built::Refused(ours) = ori.build(&list::source(&example.name), &EDITION)? else {
                bail!("ori has built it")
            };
            assert_eq!(explained(&ours), explained(&says));
        }
        (Built::Program(_), Some(code)) => bail!("rustc does not find the mistake {code}"),
        (Built::Refused(says), None) => bail!("rustc refuses it:\n{says}"),
    }
    Ok(())
}

#[test]
fn ori_does_with_every_example_what_the_list_says() -> Result<()> {
    make(&Ori::find("tests")?).map(|_| ())
}

#[test]
fn rustc_does_the_same_with_every_example_and_explains_mistakes_in_the_same_words() -> Result<()> {
    let (ori, folder, list) = (Ori::find("tests-ori")?, Scratch::new("tests-rustc")?, List::read()?);
    for example in list.example {
        compare(&ori, folder.path(), &example).with_context(|| format!("the example {}", example.name))?;
    }
    for program in list.picture.iter().map(|picture| &picture.program) {
        let built = [ori.build(&list::source(program), &EDITION)?, rustc(folder.path(), program)?];
        let [Built::Program(ours), Built::Program(theirs)] = built else { bail!("{program} is refused") };
        let [ours, theirs] = [ours.run()?, theirs.run()?];
        assert_eq!((ours.status, ours.prints), (theirs.status, theirs.prints), "{program}");
    }
    Ok(())
}

#[test]
fn every_line_of_an_example_fits_on_a_phone() -> Result<()> {
    for example in List::read()?.example {
        let source = fs::read_to_string(list::source(&example.name))?;
        let long: Vec<_> = source.lines().filter(|line| line.chars().count() > PHONE).collect();
        assert!(long.is_empty(), "{}: {long:?}", example.name);
    }
    Ok(())
}

/// A file of the website. That lies beside the examples where both are made, and nowhere else.
fn of_the_website(file: &str) -> Option<String> {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).ok()
}

#[test]
fn the_website_shows_what_this_ori_makes() -> Result<()> {
    let file = "../site/src/data/examples.json";
    let Some(shown) = of_the_website(file) else { return Ok(()) };
    let made = make(&Ori::find("tests-shown")?)?.text()?;
    let way = format!("`cargo run --release {file}` in the folder examples writes it anew");
    assert!(made == shown, "it shows something else. {way}");
    Ok(())
}

#[test]
fn the_script_that_installs_ori_ends_with_a_program_that_needs_nothing_else() -> Result<()> {
    let Some(script) = of_the_website("../site/src/install.sh") else { return Ok(()) };
    let source = script.split_once("<< 'END'\n").and_then(|(_, rest)| rest.split_once("\nEND\n"));
    let (ori, folder) = (Ori::find("tests-installed")?, Scratch::new("tests-script")?);
    let file = folder.path().join("first.rs");
    fs::write(&file, source.context("it holds no program")?.0)?;
    match ori.build(&file, &[""; 0])? {
        Built::Program(program) => assert_eq!(program.run()?.status, Ok(0)),
        Built::Refused(says) => bail!("ori refuses it:\n{says}"),
    }
    Ok(())
}

/// What somebody sees who types these lines in a folder, and whose shell finds ori and no other program.
fn types(lines: &str, folder: &Path, ori: &Ori) -> Result<String> {
    let mut shell = Command::new("/bin/sh");
    let output = shell.args(["-euc", lines]).current_dir(folder).env("PATH", ori.folder()).output()?;
    assert_eq!((output.status.code(), String::from_utf8(output.stderr)?.as_str()), (Some(0), ""));
    Ok(String::from_utf8(output.stdout)?)
}

/// Strangers start with it. In the public repository it lies above this folder, and here in the one for what only goes there.
#[test]
fn the_first_program_of_the_readme_prints_what_that_says() -> Result<()> {
    let above = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let places = ["public/README.md", "README.md"].map(|name| fs::read_to_string(above.join(name)));
    let readme = places.into_iter().find_map(Result::ok).context("there is no README")?;
    let source = fs::read_to_string(list::source("letters"))?;
    assert_eq!(blocks(&readme, "rust"), [&source]);

    let lines = blocks(&readme, "sh").into_iter().find(|block| block.contains("letters.rs"));
    let (ori, folder) = (Ori::find("tests-typed")?, Scratch::new("tests-readme")?);
    fs::write(folder.path().join("letters.rs"), source)?;
    let prints = types(lines.context("it does not say how to build the program")?, folder.path(), &ori)?;
    assert!(readme.contains(&format!("print `{}`:\n", prints.trim_end())), "it prints {prints:?}");
    Ok(())
}
