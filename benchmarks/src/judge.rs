//! Decides what state a program is in, from what both compilers made of it.
//!
//! The build of rustc that another one is compared with says how a program has to behave. That only works for a program
//! that rustc builds, that comes to an end, and that does the same each time. Such a program is right, so ori may only
//! refuse it for something that it names as missing.

use std::collections::{BTreeMap, BTreeSet};

use crate::messages::Reasons;
use crate::outcome::End;
use crate::records::{BuildId, CompilerId, State};
use crate::tables::Build;

/// What came of one build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seen {
    /// There is no program, for these reasons.
    Refused(Reasons),
    /// What the program did, each time it ran.
    Behaved(Vec<Behaviour>),
}

/// What a program did, as far as anybody outside can tell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Behaviour {
    /// `None` if it had to be stopped, because its time was up.
    pub end: Option<End>,
    pub out: Vec<u8>,
    /// What it wrote to its standard error. That holds what goes wrong, in words that each compiler chooses itself.
    pub err: Vec<u8>,
}

/// What a build started from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Start {
    /// From nothing.
    Clean,
    /// With all that an earlier build had left behind, and mostly after a change to the program. A compiler that
    /// overlooks the change would seem to be very fast.
    Again,
}

/// What is known about one program so far.
pub struct Judge {
    seen: BTreeMap<(Start, BuildId), Known>,
    /// Whether the program ends with an error on purpose.
    is_failing: bool,
}

struct Known {
    compiler: CompilerId,
    /// The build that it is compared with.
    against: Option<BuildId>,
    seen: Seen,
}

/// The signal that a program gets when it has used up its time on the processor.
const TIME_IS_UP: i32 = 24;
/// The signals that come from outside and say nothing about what a program does.
const OUTSIDE: &[(i32, &str)] =
    &[(TIME_IS_UP, ENDLESS), (25, "it writes more than it may"), (9, "the system stops it before it is done")];
const ENDLESS: &str = "it does not come to an end in the time it has";

impl Judge {
    /// For one program, of which nothing was seen yet.
    pub(crate) fn new(is_failing: bool) -> Judge {
        Judge { seen: BTreeMap::new(), is_failing }
    }

    /// Takes in what a build did in one more round.
    pub(crate) fn see(&mut self, build: &Build, start: Start, new: Seen) {
        let known = Known { compiler: build.compiler, against: build.against.clone(), seen: Seen::Behaved(vec![]) };
        let known = self.seen.entry((start, build.id.clone())).or_insert(known);
        match (&mut known.seen, new) {
            (Seen::Behaved(all), Seen::Behaved(more)) => all.extend(more),
            (seen @ Seen::Behaved(_), refused) => *seen = refused,
            // It is out already.
            (Seen::Refused(_), _) => {}
        }
    }

    /// Whether there is any use in going on with a build.
    pub(crate) fn goes_on_with(&self, build: &Build) -> bool {
        let known = self.seen.get(&(Start::Clean, build.id.clone()));
        known.is_none_or(|known| matches!(known.seen, Seen::Behaved(_))) && self.difference(&build.id).is_none()
    }

    /// Why there is nothing to compare the program with, or `None` as long as there is.
    pub(crate) fn without_reference(&self) -> Option<Vec<String>> {
        let shows_it = |known: &&Known| known.against.is_none();
        self.clean().map(|(_, known)| known).filter(shows_it).find_map(|known| match &known.seen {
            Seen::Refused(reasons) => Some(reasons.all()),
            Seen::Behaved(runs) => {
                let unfit = runs.iter().find_map(|run| run.unfit(self.is_failing));
                unfit.or_else(|| unsteady(runs)).map(|reason| vec![reason])
            }
        })
    }

    /// What a build of rustc does, if anything can be compared with it.
    pub(crate) fn reference(&self, start: Start, build: &BuildId) -> Option<&Behaviour> {
        let Seen::Behaved(runs) = &self.seen.get(&(start, build.clone()))?.seen else {
            return None;
        };
        // With another number in it, any program may fail, and then it has to fail the same way under ori.
        let may_fail = self.is_failing || start == Start::Again;
        runs.first().filter(|run| run.unfit(may_fail).is_none())
    }

    /// How a build does otherwise than the reference.
    pub(crate) fn difference(&self, build: &BuildId) -> Option<String> {
        let clean = self.difference_in(Start::Clean, build).map(|difference| format!("{build}: {difference}"));
        clean.or_else(|| Some(format!("{build}, when it builds again: {}", self.difference_in(Start::Again, build)?)))
    }

    fn difference_in(&self, start: Start, build: &BuildId) -> Option<String> {
        let known = self.seen.get(&(start, build.clone()))?;
        let against = known.against.as_ref()?;
        match &known.seen {
            Seen::Behaved(runs) => {
                let reference = self.reference(start, against)?;
                runs.iter().find_map(|run| run.difference(reference))
            }
            Seen::Refused(reasons) => {
                let wrong = match start {
                    Start::Clean => reasons.others.iter().cloned().collect(),
                    // That it built the program from nothing shows that it lacks nothing for it.
                    Start::Again => reasons.all(),
                };
                (!wrong.is_empty()).then(|| format!("it does not build: {}", wrong.join(", ")))
            }
        }
    }

    /// The state of the program, with what is missing for it or what is wrong.
    pub(crate) fn verdict(&self) -> (State, Vec<String>) {
        if let Some(reasons) = self.without_reference() {
            return (State::NoReference, reasons);
        }
        let differences = self.differences(CompilerId::Ori);
        if !differences.is_empty() {
            return (State::Differs, differences);
        }
        let (mut state, mut missing) = (State::Possible, BTreeSet::new());
        for (_, known) in self.clean().filter(|(_, known)| known.compiler == CompilerId::Ori) {
            if let Seen::Refused(reasons) = &known.seen {
                state = State::NotYet;
                missing.extend(reasons.missing.iter().cloned());
            }
        }
        (state, missing.into_iter().collect())
    }

    /// How each build by this compiler does otherwise than the one that it is compared with.
    pub(crate) fn differences(&self, compiler: CompilerId) -> Vec<String> {
        let own = self.seen.iter().filter(|(_, known)| known.compiler == compiler);
        let builds: BTreeSet<&BuildId> = own.map(|((_, build), _)| build).collect();
        builds.into_iter().filter_map(|build| self.difference(build)).collect()
    }

    /// Every build that started from nothing.
    fn clean(&self) -> impl Iterator<Item = (&BuildId, &Known)> {
        let clean = self.seen.iter().filter(|((start, _), _)| *start == Start::Clean);
        clean.map(|((_, build), known)| (build, known))
    }
}

impl Behaviour {
    /// Why a program cannot be a reference.
    fn unfit(&self, may_fail: bool) -> Option<String> {
        let outside = |signal| OUTSIDE.iter().find(|(known, _)| *known == signal).map(|(_, why)| why.to_string());
        match self.end {
            None => Some(ENDLESS.to_string()),
            Some(End::Signal(signal)) if outside(signal).is_some() => outside(signal),
            // Some programs only complain and then end as if all were well.
            Some(End::Exit(0)) if !self.out.is_empty() || self.err.is_empty() => None,
            end => (!may_fail).then(|| format!("it fails here: {}", self.complaint().unwrap_or(ended(end)))),
        }
    }

    /// The first thing that it says about what went wrong, without where in the program that was.
    fn complaint(&self) -> Option<String> {
        let err = String::from_utf8_lossy(&self.err);
        let is_about =
            |line: &&str| !line.trim().is_empty() && !line.starts_with("thread '") && !line.starts_with("note: ");
        err.lines().find(is_about).map(|line| shortened(line.trim(), 160))
    }

    fn difference(&self, reference: &Behaviour) -> Option<String> {
        let ends_alike = match (self.end, reference.end) {
            (Some(this), Some(other)) => this.is_like(other),
            (this, other) => this == other,
        };
        if !ends_alike {
            return Some(format!("it {}, and rustc's {}", ended(self.end), ended(reference.end)));
        }
        if self.out == reference.out {
            return None;
        }
        let lines = |out: &[u8]| String::from_utf8_lossy(out).lines().map(str::to_string).collect::<Vec<_>>();
        let (this, other) = (lines(&self.out), lines(&reference.out));
        let at = this.iter().zip(&other).take_while(|(a, b)| a == b).count();
        let line =
            |lines: &[String]| lines.get(at).map_or("nothing".to_string(), |line| format!("`{}`", shortened(line, 60)));
        Some(format!("line {} of its output is {}, and rustc's is {}", at + 1, line(&this), line(&other)))
    }
}

fn ended(end: Option<End>) -> String {
    match end {
        None | Some(End::Signal(TIME_IS_UP)) => "does not come to an end".to_string(),
        Some(End::Exit(code)) => format!("ends with {code}"),
        Some(End::Signal(signal)) => format!("is stopped by signal {signal}"),
        Some(End::NotStarted) => "is no program that can be started".to_string(),
    }
}

/// Runs of the same program that did not all do the same.
fn unsteady(runs: &[Behaviour]) -> Option<String> {
    let first = runs.first()?;
    let is_other = |run: &Behaviour| run.difference(first).is_some();
    runs.iter().any(is_other).then(|| "it does something else each time it runs".to_string())
}

/// Enough of a line to recognize it.
fn shortened(line: &str, enough: usize) -> String {
    match line.char_indices().nth(enough) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::Profile;

    /// Each build of ori is compared with the one of rustc that has the same name after its first word.
    fn build(id: &str) -> Build {
        let (compiler, against) = match id.split_once('-').unwrap() {
            ("rustc", _) => (CompilerId::Rustc, None),
            (_, name) => (CompilerId::Ori, Some(format!("rustc-{name}").into())),
        };
        let profile = if id.ends_with("release") { Profile::Release } else { Profile::Debug };
        let (flags, cache, stay) = (vec![], vec![], vec![]);
        let (program, alone) = (None, false);
        Build { id: id.into(), compiler, profile, flags, cache, stay, program, alone, against, note: None }
    }

    fn did(end: End, out: &str) -> Behaviour {
        Behaviour { end: Some(end), out: out.as_bytes().to_vec(), err: vec![] }
    }

    fn ran(out: &str) -> Seen {
        Seen::Behaved(vec![did(End::Exit(0), out); 2])
    }

    fn refused(missing: &[&str], others: &[&str]) -> Seen {
        let [missing, others] =
            [missing, others].map(|reasons| reasons.iter().map(|reason| reason.to_string()).collect());
        Seen::Refused(Reasons { missing, others })
    }

    fn judge(seen: Vec<(&str, Seen)>) -> Judge {
        let mut judge = Judge::new(false);
        for (id, seen) in seen {
            judge.see(&build(id), Start::Clean, seen);
        }
        judge
    }

    #[test]
    fn a_program_is_possible_if_every_build_does_what_rustcs_does() {
        // What rustc makes of it may depend on the profile, for example where a number grows too large.
        let seen = vec![
            ("rustc-debug", ran("1")),
            ("rustc-release", ran("2")),
            ("ori-debug", ran("1")),
            ("ori-release", ran("2")),
        ];
        assert_eq!(judge(seen).verdict(), (State::Possible, vec![]));
        let seen = vec![
            ("rustc-debug", ran("1")),
            ("rustc-release", ran("2")),
            ("ori-debug", ran("1")),
            ("ori-release", ran("1")),
        ];
        let wrong = "ori-release: line 1 of its output is `1`, and rustc's is `2`".to_string();
        assert_eq!(judge(seen).verdict(), (State::Differs, vec![wrong]));
    }

    #[test]
    fn only_the_build_that_is_named_says_how_a_program_has_to_behave() {
        // Both have the same profile, and one of them comes before the other in every order.
        let verdict = |plain: &str, debug: &str| {
            let seen = vec![("rustc-debug", ran(debug)), ("rustc-plain", ran(plain)), ("ori-plain", ran("1"))];
            judge(seen).verdict().0
        };
        assert_eq!((verdict("1", "2"), verdict("2", "1")), (State::Possible, State::Differs));
        // Without the one that is named, there is nothing to say about it.
        let judge = judge(vec![("rustc-debug", ran("1")), ("ori-plain", ran("2"))]);
        assert_eq!((judge.difference(&"ori-plain".into()), judge.verdict().0), (None, State::Possible));
    }

    #[test]
    fn what_ori_refuses_is_not_possible_yet() {
        let seen = vec![
            ("rustc-debug", ran("1")),
            ("ori-debug", refused(&["strings", "arrays"], &[])),
            ("ori-release", refused(&["arrays"], &[])),
        ];
        let judge = judge(seen);
        assert_eq!(judge.verdict(), (State::NotYet, vec!["arrays".to_string(), "strings".to_string()]));
        assert!(!judge.goes_on_with(&build("ori-debug")) && judge.goes_on_with(&build("rustc-debug")));
    }

    /// Something may be missing for it at the same time. Nobody would ever notice the mistake if that counted for more.
    #[test]
    fn a_right_program_that_ori_refuses_for_anything_else_is_a_difference() {
        for missing in [&[][..], &["arrays"]] {
            let judge = judge(vec![
                ("rustc-debug", ran("1")),
                ("rustc-release", ran("1")),
                ("ori-debug", refused(missing, &["mismatched types", "a crash"])),
                ("ori-release", refused(&["strings"], &[])),
            ]);
            let wrong = "ori-debug: it does not build: a crash, mismatched types".to_string();
            assert_eq!(judge.verdict(), (State::Differs, vec![wrong]));
            assert!(!judge.goes_on_with(&build("ori-debug")));
        }
    }

    #[test]
    fn something_wrong_counts_for_more_than_something_missing() {
        let seen = vec![
            ("rustc-debug", ran("1")),
            ("rustc-release", ran("1")),
            ("ori-debug", refused(&["x"], &[])),
            ("ori-release", ran("2")),
        ];
        assert_eq!(judge(seen).verdict().0, State::Differs);
    }

    #[test]
    fn a_program_that_changes_or_does_not_end_is_no_reference() {
        let changing = Seen::Behaved(vec![did(End::Exit(0), "1"), did(End::Exit(0), "2")]);
        let endless = Seen::Behaved(vec![Behaviour { end: None, ..did(End::Exit(0), "") }]);
        let chatty = Seen::Behaved(vec![did(End::Signal(25), "x")]);
        let killed = Seen::Behaved(vec![did(End::Signal(9), "x")]);
        let slow = Seen::Behaved(vec![did(End::Signal(TIME_IS_UP), "x")]);
        let invalid = refused(&[], &["no `rand`"]);
        let unfit = [
            (changing, "each time"),
            (endless, "end"),
            (slow, "end"),
            (chatty, "more than"),
            (killed, "stops"),
            (invalid, "rand"),
        ];
        for (seen, why) in unfit {
            let judge = judge(vec![("rustc-debug", ran("1")), ("rustc-release", seen), ("ori-debug", ran("wrong"))]);
            let (state, reasons) = judge.verdict();
            assert_eq!(state, State::NoReference);
            assert!(reasons[0].contains(why), "{reasons:?}");
        }
    }

    #[test]
    fn a_reference_that_changes_in_a_later_round_is_none_any_more() {
        let mut judge = judge(vec![("rustc-debug", ran("1")), ("ori-debug", ran("2"))]);
        assert_eq!(judge.verdict().0, State::Differs);
        judge.see(&build("rustc-debug"), Start::Clean, ran("2"));
        assert_eq!(judge.verdict().0, State::NoReference);
    }

    #[test]
    fn a_change_that_a_compiler_overlooks_or_stumbles_over_is_a_difference() {
        let verdict = |rustc: Seen, ori: Seen| {
            let mut judge = judge(vec![("rustc-debug", ran("1")), ("ori-debug", ran("1"))]);
            judge.see(&build("rustc-debug"), Start::Again, rustc);
            judge.see(&build("ori-debug"), Start::Again, ori);
            judge.verdict()
        };
        assert_eq!(verdict(ran("2"), ran("2")), (State::Possible, vec![]));
        let old = "ori-debug, when it builds again: line 1 of its output is `1`, and rustc's is `2`".to_string();
        assert_eq!(verdict(ran("2"), ran("1")), (State::Differs, vec![old]));
        let broken = "ori-debug, when it builds again: it does not build: x, y".to_string();
        assert_eq!(verdict(ran("2"), refused(&["x"], &["y"])), (State::Differs, vec![broken]));
        // With another number, a program may never end. Then there is nothing to say about it.
        let endless = Seen::Behaved(vec![Behaviour { end: None, ..did(End::Exit(0), "") }]);
        assert_eq!(verdict(endless, ran("1")), (State::Possible, vec![]));
        // It may also fail, and then it has to fail with both.
        let failed = || Seen::Behaved(vec![did(End::Exit(101), "")]);
        assert_eq!(verdict(failed(), failed()), (State::Possible, vec![]));
        assert_eq!(verdict(failed(), ran("1")).0, State::Differs);
    }

    #[test]
    fn a_compiler_that_stumbles_is_wrong_whatever_there_is_to_compare() {
        // No change to the program was possible, and all that is known of this build is that it did not get further.
        let mut judge = judge(vec![("rustc-debug", ran("1"))]);
        judge.see(&build("ori-debug"), Start::Again, refused(&["x"], &[]));
        let stumbled = "ori-debug, when it builds again: it does not build: x".to_string();
        assert_eq!(judge.verdict(), (State::Differs, vec![stumbled]));
        assert!(!judge.goes_on_with(&build("ori-debug")));
    }

    #[test]
    fn how_a_program_ends_matters_as_much_as_what_it_prints() {
        let reference = did(End::Exit(0), "a\nb\n");
        assert_eq!(did(End::Exit(0), "a\nb\n").difference(&reference), None);
        assert_eq!(
            did(End::Exit(3), "a\nb\n").difference(&reference).unwrap(),
            "it ends with 3, and rustc's ends with 0"
        );
        let missing = did(End::Exit(0), "a\n").difference(&reference).unwrap();
        assert_eq!(missing, "line 2 of its output is nothing, and rustc's is `b`");
        let endless = Behaviour { end: None, ..did(End::Exit(0), "") }.difference(&reference).unwrap();
        assert_eq!(endless, "it does not come to an end, and rustc's ends with 0");
        // Both abort, each in its own way.
        assert_eq!(did(End::Signal(4), "x").difference(&did(End::Signal(6), "x")), None);
        assert_eq!(shortened(&"ä".repeat(61), 60), format!("{}…", "ä".repeat(60)));
    }

    #[test]
    fn a_program_that_fails_is_a_reference_only_if_it_means_to() {
        let panic =
            "\nthread 'main' (2) panicked at program.rs:1:2:\nno such file\nnote: run with `RUST_BACKTRACE=1`\n";
        let failed = |end: End, out: &str, err: &str| Behaviour { err: err.as_bytes().to_vec(), ..did(end, out) };
        let reason = |run: Behaviour, is_failing: bool| {
            let mut judge = Judge::new(is_failing);
            judge.see(&build("rustc-debug"), Start::Clean, Seen::Behaved(vec![run]));
            judge.without_reference().map(|reasons| reasons.join(","))
        };
        let cases = [
            (failed(End::Exit(101), "", panic), "it fails here: no such file"),
            (failed(End::Signal(6), "some", panic), "it fails here: no such file"),
            (failed(End::Exit(3), "some", ""), "it fails here: ends with 3"),
            (failed(End::Exit(0), "", "no words\n"), "it fails here: no words"),
        ];
        for (run, expected) in cases {
            assert_eq!(reason(run.clone(), false).as_deref(), Some(expected));
            assert_eq!(reason(run, true), None);
        }
        // A warning beside the output is nothing to worry about, and neither is saying nothing at all.
        assert_eq!(reason(failed(End::Exit(0), "42", "by the way\n"), false), None);
        assert_eq!(reason(failed(End::Exit(0), "", ""), false), None);
    }
}
