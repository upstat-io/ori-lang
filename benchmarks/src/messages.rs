//! What a compiler says on its standard error: its errors, and how long its passes took.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::outcome::End;
use crate::tables::Step;

/// Everything that one build said, in order.
#[derive(Debug, Default, PartialEq)]
pub struct Said {
    pub errors: Vec<String>,
    /// Milliseconds for each pass. Nothing for one that was there more than once: several threads can have been at it at
    /// the same time, so that the sum is no time on the clock.
    pub passes: BTreeMap<String, Option<f64>>,
    /// What is neither, such as the last words of a compiler that crashed.
    pub other: Vec<String>,
}

/// Why there is no program. Each reason is there once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reasons {
    /// What ori says it does not support yet, by its name alone.
    pub missing: BTreeSet<String>,
    /// What else a compiler has against the program, and how it ended if its errors do not explain that.
    pub others: BTreeSet<String>,
}

impl Reasons {
    /// All of them, with what is missing first.
    pub(crate) fn all(&self) -> Vec<String> {
        self.missing.iter().chain(&self.others).cloned().collect()
    }
}

#[derive(Deserialize)]
struct Diagnostic {
    message: String,
    level: String,
}

#[derive(Deserialize)]
struct Pass {
    pass: String,
    time: f64,
}

impl Said {
    /// Both compilers write one object of JSON on each line, and `time: ` in front of those that hold a time.
    pub(crate) fn read(text: &str) -> Said {
        let mut said = Said::default();
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            if let Some(Pass { pass, time }) =
                line.strip_prefix("time: ").and_then(|json| serde_json::from_str(json).ok())
            {
                said.passes.entry(pass).and_modify(|known| *known = None).or_insert(Some(time * 1e3));
            } else if let Ok(Diagnostic { message, level }) = serde_json::from_str(line) {
                // The last one only counts the others.
                if level.starts_with("error") && !message.starts_with("aborting due to") {
                    said.errors.push(message);
                }
            } else {
                said.other.push(line.to_string());
            }
        }
        said
    }

    /// Why there is no program after this build, as the compiler worded it.
    pub(crate) fn reasons(&self, end: Option<End>) -> Reasons {
        let mut reasons = Reasons::default();
        for error in &self.errors {
            match error.strip_prefix("ori does not support ").and_then(|rest| rest.strip_suffix(" yet")) {
                // A comma before the last word belongs to the sentence and not to the name.
                Some(missing) => reasons.missing.insert(missing.trim_end_matches(',').to_string()),
                None => reasons.others.insert(error.clone()),
            };
        }
        // A compiler that has shown its errors ends with 1. Any other end is a reason of its own.
        if self.errors.is_empty() || end != Some(End::Exit(1)) {
            reasons.others.insert(self.ended(end));
        }
        reasons
    }

    /// How the compiler ended, with the first thing it said that is neither an error nor a time.
    fn ended(&self, end: Option<End>) -> String {
        let ended = match end {
            None => return "the compiler did not come to an end".to_string(),
            Some(End::Exit(0)) => return "the compiler wrote no program".to_string(),
            Some(End::NotStarted) => return "the compiler cannot be started".to_string(),
            Some(End::Exit(code)) => format!("the compiler ended with {code}"),
            Some(End::Signal(signal)) => format!("the compiler was stopped by signal {signal}"),
        };
        match self.other.first() {
            Some(words) => format!("{ended}: {words}"),
            None => ended,
        }
    }

    /// How long each of these took, in milliseconds. One that this compiler has no pass for is not there, and neither is one
    /// with a pass whose time is not known.
    pub(crate) fn times(&self, steps: &[Step]) -> BTreeMap<String, f64> {
        self.sums(steps).filter_map(|(step, time)| Some((step.id.clone(), time?))).collect()
    }

    /// The same for the steps of a build, with the one without passes: what all others leave over of the whole time.
    pub(crate) fn steps(&self, steps: &[Step], whole: f64) -> BTreeMap<String, f64> {
        let mut times = self.times(steps);
        let others = self.sums(steps).map(|(_, time)| time).sum::<Option<f64>>();
        let left_over = steps.iter().find(|step| step.passes.is_empty());
        if let (Some(step), Some(others), false) = (left_over, others, times.is_empty()) {
            times.insert(step.id.clone(), (whole - others).max(0.0));
        }
        times
    }

    /// What the passes of each of these come to that this compiler has any for. `None` if one of them has no known time.
    fn sums<'a>(&'a self, steps: &'a [Step]) -> impl Iterator<Item = (&'a Step, Option<f64>)> {
        let passes = |step: &Step| step.passes.iter().filter_map(|pass| self.passes.get(pass)).collect::<Vec<_>>();
        let named = steps.iter().map(move |step| (step, passes(step))).filter(|(_, passes)| !passes.is_empty());
        named.map(|(step, passes)| (step, passes.into_iter().copied().sum()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(id: &str, passes: &[&str]) -> Step {
        Step {
            id: id.into(),
            title: id.into(),
            passes: passes.iter().map(|pass| pass.to_string()).collect(),
            note: None,
        }
    }

    #[test]
    fn errors_and_times_are_told_apart() {
        let text = concat!(
            r#"{"$message_type":"diagnostic","message":"unused variable: `x`","code":null,"level":"warning","spans":[]}"#,
            "\n",
            r#"time: {"pass":"parse_crate","time":0.0025,"rss_start":1,"rss_end":2}"#,
            "\n",
            r#"{"$message_type":"diagnostic","message":"ori does not support arrays yet","level":"error"}"#,
            "\n",
            r#"time: {"pass":"drop_ast","time":0.0015,"rss_start":1,"rss_end":2}"#,
            "\n",
            r#"time: {"pass":"drop_ast","time":0.0015,"rss_start":1,"rss_end":2}"#,
            "\n",
            r#"time: {"pass":"drop_ast","time":0.0015,"rss_start":1,"rss_end":2}"#,
            "\n",
            r#"{"$message_type":"diagnostic","message":"aborting due to 2 previous errors","level":"error"}"#,
            "\n\nnot json\n",
        );
        let said = Said::read(text);
        assert_eq!(said.errors, ["ori does not support arrays yet"]);
        // How long one pass took that ran three times, nobody knows.
        assert_eq!(said.passes, [("drop_ast".to_string(), None), ("parse_crate".to_string(), Some(2.5))].into());
        assert_eq!(said.other, ["not json"]);
    }

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn what_ori_lacks_is_told_from_everything_else_and_named_once() {
        let errors = [
            "ori does not support strings, which it will, yet",
            "unresolved import `rand`",
            "ori does not support arrays yet",
            // These only look like it.
            "ori does not support this",
            "this is not done yet",
        ];
        let errors = errors.iter().chain(&errors).map(|error| error.to_string()).collect();
        let reasons = Said { errors, ..Said::default() }.reasons(Some(End::Exit(1)));
        let missing = ["arrays", "strings, which it will"];
        let others = ["ori does not support this", "this is not done yet", "unresolved import `rand`"];
        assert_eq!((&reasons.missing, &reasons.others), (&set(&missing), &set(&others)));
        assert_eq!(reasons.all(), [missing.as_slice(), &others].concat());
    }

    #[test]
    fn an_end_that_no_error_explains_is_a_reason() {
        let others = |errors: &[&str], other: &[&str], end| {
            let [errors, other] = [errors, other].map(|words| words.iter().map(|word| word.to_string()).collect());
            Said { errors, other, ..Said::default() }.reasons(end).others
        };
        let refusal = ["ori does not support arrays yet"];
        let last_words = ["thread 'rustc' panicked", "note: more"];
        let ends = [
            (None, "the compiler did not come to an end", ""),
            (Some(End::Exit(0)), "the compiler wrote no program", ""),
            (Some(End::NotStarted), "the compiler cannot be started", ""),
            (Some(End::Exit(101)), "the compiler ended with 101", ": thread 'rustc' panicked"),
            (Some(End::Signal(11)), "the compiler was stopped by signal 11", ": thread 'rustc' panicked"),
        ];
        for (end, ended, words) in ends {
            assert_eq!(others(&[], &[], end), set(&[ended]));
            // It is one even if the compiler had something else to say before.
            assert_eq!(others(&refusal, &last_words, end), set(&[&format!("{ended}{words}")]));
        }
        assert_eq!(others(&[], &[], Some(End::Exit(1))), set(&["the compiler ended with 1"]));
        assert_eq!(others(&refusal, &last_words, Some(End::Exit(1))), set(&[]));
    }

    #[test]
    fn a_step_adds_up_its_passes_and_the_rest_is_what_is_left() {
        let said = |resolve| {
            let passes = [("parse", Some(2.0)), ("expand", Some(3.0)), ("resolve", resolve), ("unknown", Some(9.0))];
            Said { passes: passes.map(|(pass, time)| (pass.to_string(), time)).into(), ..Said::default() }
        };
        let steps = [
            step("reading", &["parse"]),
            step("names", &["expand", "resolve"]),
            step("borrows", &["borrowck"]),
            step("rest", &[]),
        ];
        let times = |resolve, whole| said(resolve).steps(&steps, whole).into_iter().collect::<Vec<_>>();
        let [reading, names] = [("reading".to_string(), 2.0), ("names".to_string(), 7.0)];
        assert_eq!(times(Some(4.0), 20.0), [names, reading.clone(), ("rest".into(), 11.0)]);
        assert_eq!(times(Some(4.0), 5.0)[2], ("rest".into(), 0.0));
        // Where one pass is not known, neither is its step, nor what is left.
        assert_eq!(times(None, 20.0), std::slice::from_ref(&reading));
        assert_eq!(Said::default().steps(&steps, 20.0), BTreeMap::new());
        // By themselves they leave nothing over.
        assert_eq!(said(None).times(&steps), [reading].into());
    }

    #[test]
    fn whatever_a_compiler_writes_is_read_to_the_end() {
        for text in [
            "",
            "{",
            "time: ",
            "time: {}",
            "time: [1]",
            "null",
            "{\"message\":1}",
            "\u{0}\u{ffff}",
            "time: {\"pass\":\"x\",\"time\":null}",
        ] {
            let said = Said::read(text);
            assert!(said.errors.is_empty() && said.passes.is_empty(), "{text}");
            assert_eq!(said.other.len(), text.lines().count(), "{text}");
        }
    }
}
