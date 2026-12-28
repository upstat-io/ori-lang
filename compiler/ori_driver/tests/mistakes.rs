//! What is wrong with a program is said in the words that rustc has for it, and at the same place.
#![expect(clippy::unwrap_used, reason = "a test stops where something is missing")]

mod support;

use ori_samples::Random;
use rustc_feature::UNSTABLE_LANG_FEATURES;
use rustc_span::create_default_session_globals_then;
use support::{
    Folder, Verdict, compare_messages, for_each, messages, ori, ori_for, root, rustc, rustc_for, sorted, sources,
};

#[test]
fn both_compilers_say_the_same() {
    for (name, verdict) in [("mistakes", Verdict::Refused), ("warnings", Verdict::Accepted)] {
        let sources = sources(&root().join("compiler/ori_driver/tests").join(name));
        assert!(!sources.is_empty());
        let folder = Folder::new(name);
        for_each(&sources, |source| compare_messages(source, &folder, verdict));
    }
}

/// What random programs say at their beginning instead of that nobody wants warnings. The first warning of a kind says
/// which lint it comes from. So that this is the same one for both compilers, there is one of each kind here.
const WARNED: &str = "#![allow(unused)]
#![warn(unused_assignments, unused_mut, unused_variables)]

fn needless(a: i32) -> i32 {
    let mut b = 1;
    b = 2;
    let mut c = 3;
    b + c
}
";

#[test]
fn both_compilers_warn_of_the_same_in_random_programs() {
    let folder = Folder::new("warnings-random");
    let shared = root().join("compiler/ori_driver/tests/programs/shared/mod.rs");
    std::fs::create_dir(folder.file("shared")).unwrap();
    std::fs::copy(shared, folder.file("shared/mod.rs")).unwrap();
    let mut random = Random::default();
    for at in 0..60 {
        let source = ori_samples::source(&mut random, 40);
        let (attributes, rest) = source.split_once("#![allow(warnings, ").unwrap();
        let (allowed, rest) = rest.split_once('\n').unwrap();
        let text = format!("{attributes}#![allow({allowed}\n{WARNED}{rest}");
        std::fs::write(folder.file(&format!("random{at}.rs")), text).unwrap();
    }
    for_each(&sources(&folder.file("")), |source| compare_messages(source, &folder, Verdict::Accepted));
}

const PLAIN_PROGRAM: &str = "#![warn(unused_features)]
#![allow(incomplete_features, internal_features)]
#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[link(name = \"c\")]
unsafe extern \"C\" {}

const fn low_bits(of: i32) -> i32 {
    of & 7
}

#[unsafe(no_mangle)]
extern \"C\" fn main() -> i32 {
    low_bits(14)
}
";

/// Compares what both compilers say about features that a program asks for and does not need.
fn compare_features(features: &[String], folder: &Folder) -> Result<(), String> {
    let source = folder.file(&format!("{}-and-{}-more.rs", features[0], features.len() - 1));
    std::fs::write(&source, format!("#![feature({})]\n{PLAIN_PROGRAM}", features.join(", "))).unwrap();
    let [ours, theirs] = [("ori", ori()), ("rustc", rustc())].map(|(name, mut compiler)| {
        let output = compiler.arg("-o").arg(source.with_extension(name)).arg(&source).output().unwrap();
        let messages = String::from_utf8(output.stderr).unwrap();
        (output.status.success(), sorted(&messages.split("\n\n").map(String::from).collect::<Vec<_>>()))
    });
    if ours != theirs {
        return Err(format!("\nori: {ours:#?}\nrustc: {theirs:#?}"));
    }
    // Some do not go together, and then nobody looks for those that are not needed.
    if !ours.0 && features.len() > 1 {
        return features.iter().try_for_each(|feature| compare_features(std::slice::from_ref(feature), folder));
    }
    Ok(())
}

#[test]
fn features_that_nothing_needs_are_named() {
    let folder = Folder::new("features");
    let names = || UNSTABLE_LANG_FEATURES.iter().map(|feature| feature.name.to_string()).collect();
    let mut features: Vec<String> = create_default_session_globals_then(names);
    // Only the standard library may use it, and ori refuses it.
    features.retain(|feature| feature != "staged_api");
    let groups: Vec<&[String]> = features.chunks(16).collect();
    for_each(&groups, |features| compare_features(features, &folder));
}

/// Who asks for names that a later edition uses as keywords: the edition of the program, what stands on the command line, at
/// the beginning of the program, and at the beginning of its module.
const QUESTIONS_ABOUT_KEYWORDS: [(&str, &str, &str, &str); 11] = [
    ("2015", "", "", ""),
    ("2015", "-W keyword-idents", "", ""),
    ("2015", "-D keyword_idents_2018", "", ""),
    ("2015", "--force-warn keyword-idents-2024", "#![allow(keyword_idents)]", ""),
    ("2021", "-W keyword-idents-2018", "", ""),
    ("2021", "-W rust-2024-compatibility", "", ""),
    ("2021", "-Z crate-attr=warn(keyword_idents)", "", ""),
    ("2021", "", "#![warn(keyword_idents_2024)]", ""),
    ("2021", "", "#![cfg_attr(target_os = \"linux\", deny(rust_2024_compatibility))]", ""),
    ("2021", "", "", "#![warn(keyword_idents_2024)]"),
    ("2021", "", "", "#[deny(keyword_idents)]"),
];

/// These lints look at the code before macros are expanded, and no others do.
#[test]
fn whoever_asks_is_told_which_names_become_keywords() {
    let folder = Folder::new("keywords");
    let numbered: Vec<_> = QUESTIONS_ABOUT_KEYWORDS.iter().enumerate().collect();
    for_each(&numbered, |(at, (edition, options, in_program, in_module))| {
        let place = folder.file(&at.to_string());
        std::fs::create_dir(&place).unwrap();
        let module = "macro_rules! make { ($name:ident) => { pub fn $name() -> i32 { let gen = 7; gen } } }
            make!(gen);";
        std::fs::write(place.join("module.rs"), format!("{in_module}\n{module}")).unwrap();
        let program = PLAIN_PROGRAM.replace("low_bits(14)", "let gen = module::gen(); low_bits(gen)");
        let program = format!("{in_program}\n{program}mod module;\n");
        std::fs::write(place.join("program.rs"), program).unwrap();
        let [ours, theirs] = [("ori", ori_for(edition)), ("rustc", rustc_for(edition))].map(|(name, mut compiler)| {
            compiler.args(options.split_whitespace()).args(["-o", name, "program.rs"]);
            let output = compiler.current_dir(&place).output().unwrap();
            let messages = String::from_utf8(output.stderr).unwrap();
            (output.status.success(), sorted(&messages.split("\n\n").map(String::from).collect::<Vec<_>>()))
        });
        if ours == theirs { Ok(()) } else { Err(format!("ori: {ours:#?}\nrustc: {theirs:#?}")) }
    });
}

/// The first lines of each message: what is wrong, and with the second one also where.
fn beginnings(messages: &[String], lines: usize) -> Vec<String> {
    let beginnings = messages.iter().map(|message| message.lines().take(lines).collect::<Vec<_>>().join("\n"));
    let mut beginnings: Vec<String> = beginnings
        // rustc says that a variable is possibly without a value where ori is sure of it.
        .map(|text| {
            text.replace(" on any path leading to this point", "")
                .replace("is possibly-uninitialized", "isn't initialized")
        })
        .collect();
    beginnings.sort();
    beginnings
}

fn compare_beginnings(folder: &str, lines: usize) {
    let sources = sources(&root().join("compiler/ori_driver/tests/mistakes").join(folder));
    assert!(!sources.is_empty());
    let results = Folder::new(&format!("mistakes-{folder}"));
    for_each(&sources, |source| {
        let [ours, theirs] = messages(source, &results, Verdict::Refused);
        if ours == theirs {
            return Err("both compilers say the same, so this belongs to the other mistakes".into());
        }
        let (ours, theirs) = (beginnings(&ours, lines), beginnings(&theirs, lines));
        if ours == theirs { Ok(()) } else { Err(format!("ori: {ours:#?}\nrustc: {theirs:#?}")) }
    });
}

#[test]
fn in_other_words_they_find_the_same_mistakes_at_the_same_places() {
    compare_beginnings("other-words", 2);
}

#[test]
fn at_other_places_they_find_the_same_mistakes() {
    compare_beginnings("other-place", 1);
}
