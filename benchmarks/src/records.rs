//! What a run writes down: one record on each line, told apart by its field `record`.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

macro_rules! ids {
    ($($(#[$about:meta])* $name:ident,)*) => {$(
        $(#[$about])*
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl<T: Into<String>> From<T> for $name {
            fn from(id: T) -> $name {
                $name(id.into())
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.pad(&self.0)
            }
        }
    )*};
}

ids! {
    /// The folder of a task in the collection, such as `Ackermann-function`.
    TaskId,
    /// Such as `ackermann-function-1` for a published program and `own/ackermann-function` for one of ours.
    ProgramId,
    /// Such as `rustc-debug`.
    BuildId,
    /// Such as `compile.clean.clock`.
    MetricId,
    /// When a run began.
    RunId,
}

/// One line of a recording.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "record", rename_all = "snake_case")]
pub enum Record {
    Source(Source),
    Metric(Metric),
    Build(Build),
    Task(Task),
    Program(Program),
    Run(Run),
    Result(Outcome),
}

/// Where the tasks and the published programs come from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub name: String,
    pub url: String,
    pub commit: String,
    pub license: String,
}

/// Something that is measured, and how its figures are to be read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metric {
    pub id: MetricId,
    pub title: String,
    pub group: Group,
    pub unit: String,
    pub better: Better,
    /// Whether it comes out the same each time, or nearly so.
    pub exact: bool,
    pub how: String,
    /// The least that a program has to come to with every build of ori to count here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counts_from: Option<f64>,
}

impl Metric {
    /// Whether a program counts that came to this with the builds of ori.
    pub fn counts(&self, ours: impl IntoIterator<Item = f64>) -> bool {
        self.counts_from.is_none_or(|least| ours.into_iter().all(|value| value >= least))
    }
}

/// What a metric is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    Compiling,
    Resources,
    Program,
    Running,
}

/// Which of two figures is the better one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Better {
    Lower,
    Higher,
}

/// One compiler with one set of flags.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Build {
    pub id: BuildId,
    pub compiler: CompilerId,
    pub profile: Profile,
    pub version: String,
    pub flags: Vec<String>,
    /// The build of rustc that every figure of this one is compared with. Those of rustc have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub against: Option<BuildId>,
    /// What has to be known to read its figures, in one sentence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// The compilers that are compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompilerId {
    /// The one that says how a program has to behave.
    Rustc,
    Ori,
}

/// Whether a build is there to be made quickly or to run quickly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    Debug,
    Release,
}

/// A task of Rosetta Code.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: TaskId,
    pub title: String,
    pub url: String,
}

/// A program that is measured.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Program {
    pub id: ProgramId,
    /// The large program solves no task.
    pub task: Option<TaskId>,
    pub origin: Origin,
    pub file: String,
    pub url: Option<String>,
    pub lines: u64,
    pub state: State,
    /// What ori lacks for it, what ori does wrong with it, or why there is nothing to compare it with.
    pub missing: Vec<String>,
}

/// Who has written a program: somebody on Rosetta Code, or this project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Published,
    Own,
}

/// What has come of a program with ori.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Every build with ori behaves as the one with rustc.
    Possible,
    /// ori does not build it, and all that it says against it is what it does not support yet.
    NotYet,
    /// It does something else than rustc's, or ori does not build it for a reason that is a mistake of ori.
    Differs,
    /// There is nothing to compare it with.
    NoReference,
}

/// One time that everything was measured.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub id: RunId,
    pub at: String,
    /// How long the measuring took, without the time in which others had their turn on the machine.
    pub ms: u64,
    /// The commit that the project was at.
    pub commit: String,
    /// The version that ori says it has.
    pub release: String,
    pub machine: Machine,
    /// The share of the processors that was busy with something else, from 0 to 1.
    pub busy: f64,
    /// Whether programs were left out, because only some were wanted or the run ended before the last one. What the others
    /// come to together then says nothing about all of them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub partial: bool,
}

/// What a run was made on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Machine {
    pub cpu: String,
    pub cores: u64,
    pub memory: u64,
    pub kernel: String,
}

/// One figure of one program with one build.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub program: ProgramId,
    pub build: BuildId,
    pub metric: MetricId,
    pub run: RunId,
    #[serde(flatten)]
    pub value: Value,
}

/// The middle of some samples, and the smallest and the largest of them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Value {
    pub value: f64,
    pub low: f64,
    pub high: f64,
    pub samples: usize,
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.pad(match self {
            State::Possible => "possible",
            State::NotYet => "not yet",
            State::Differs => "differs",
            State::NoReference => "no reference",
        })
    }
}

impl Value {
    /// `None` without any samples: what was not measured stays missing and never becomes a zero.
    pub(crate) fn of(samples: &[f64]) -> Option<Value> {
        let mut samples: Vec<f64> = samples.iter().copied().map(short).collect();
        let value = middle(&mut samples)?;
        Some(Value { value, low: *samples.first()?, high: *samples.last()?, samples: samples.len() })
    }

    /// The same figure with another value in the middle, which the smallest and the largest lie around as before.
    pub(crate) fn with(self, value: f64) -> Value {
        let value = short(value);
        Value { value, low: self.low.min(value), high: self.high.max(value), ..self }
    }

    /// This share of everything about it, and never more than that, so that parts of a whole do not come to more than it.
    pub(crate) fn cut_to(self, share: f64) -> Value {
        let [value, low, high] = [self.value, self.low, self.high].map(|value| (value * share * 1e3).floor() / 1e3);
        Value { value, low, high, ..self }
    }
}

/// A figure without its last digits. Finer than a millionth of a second or a thousandth of a byte, there is nothing but
/// noise.
fn short(figure: f64) -> f64 {
    (figure * 1e3).round() / 1e3
}

/// The value in the middle, or what lies half way between the two there. Puts all of them in order.
pub(crate) fn middle(values: &mut [f64]) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    let half = values.len() / 2;
    let above = *values.get(half)?;
    Some(if values.len() % 2 == 1 { above } else { (values[half - 1] + above) / 2.0 })
}

/// All samples of one program with one build.
pub type Samples = BTreeMap<MetricId, Vec<f64>>;

/// Writes one record on each line.
pub fn to_lines(records: &[Record]) -> String {
    let line = |record: &Record| serde_json::to_string(record).expect("records are plain data") + "\n";
    records.iter().map(line).collect()
}

/// Reads them back.
pub fn from_lines(text: &str) -> serde_json::Result<Vec<Record>> {
    text.lines().map(serde_json::from_str).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_of_samples_and_their_spread() {
        assert_eq!(Value::of(&[]), None);
        assert_eq!(Value::of(&[3.0]), Some(Value { value: 3.0, low: 3.0, high: 3.0, samples: 1 }));
        assert_eq!(Value::of(&[9.0, 1.0, 2.0]), Some(Value { value: 2.0, low: 1.0, high: 9.0, samples: 3 }));
        assert_eq!(Value::of(&[4.0, 1.0, 9.0, 2.0]), Some(Value { value: 3.0, low: 1.0, high: 9.0, samples: 4 }));
        assert_eq!(Value::of(&[73.56899999999999]).unwrap().value, 73.569);
    }

    #[test]
    fn a_line_has_the_fields_that_its_readers_know() {
        let outcome = Outcome {
            program: "own/a+b".into(),
            build: "ori-debug".into(),
            metric: "run.clock".into(),
            run: "2030-01-31T10:00:00Z".into(),
            value: Value { value: 1.5, low: 1.0, high: 2.0, samples: 3 },
        };
        let program = Program {
            id: "own/a+b".into(),
            task: Some("A+B".into()),
            origin: Origin::Own,
            file: "benchmarks/own/a+b.rs".into(),
            url: None,
            lines: 12,
            state: State::NotYet,
            missing: vec!["arrays".into()],
        };
        let build = |id: &str, compiler, against: Option<&str>, note: Option<&str>| {
            let (against, note) = (against.map(BuildId::from), note.map(str::to_string));
            let (version, flags) = ("1".into(), vec!["-g".into()]);
            Record::Build(Build { id: id.into(), compiler, profile: Profile::Debug, version, flags, against, note })
        };
        let run = |partial| {
            let (id, at) = (outcome.run.clone(), outcome.run.to_string());
            let (commit, release) = ("c0ffee".into(), "0.1.0".into());
            let machine = Machine { cpu: "8086".into(), cores: 1, memory: 640, kernel: "1".into() };
            Record::Run(Run { id, at, ms: 7, commit, release, machine, busy: 0.5, partial })
        };
        let records = [
            build("rustc-debug", CompilerId::Rustc, None, None),
            build("ori-debug", CompilerId::Ori, Some("rustc-debug"), Some("Young.")),
            Record::Program(program),
            run(false),
            run(true),
            Record::Result(outcome),
        ];
        let lines = to_lines(&records);
        let expected = concat!(
            r#"{"record":"build","id":"rustc-debug","compiler":"rustc","profile":"debug","version":"1","flags":["-g"]}"#,
            "\n",
            r#"{"record":"build","id":"ori-debug","compiler":"ori","profile":"debug","version":"1","flags":["-g"],"#,
            r#""against":"rustc-debug","note":"Young."}"#,
            "\n",
            r#"{"record":"program","id":"own/a+b","task":"A+B","origin":"own","file":"benchmarks/own/a+b.rs","url":null,"#,
            r#""lines":12,"state":"not_yet","missing":["arrays"]}"#,
            "\n",
            r#"{"record":"run","id":"2030-01-31T10:00:00Z","at":"2030-01-31T10:00:00Z","ms":7,"commit":"c0ffee","#,
            r#""release":"0.1.0","machine":{"cpu":"8086","cores":1,"memory":640,"kernel":"1"},"busy":0.5}"#,
            "\n",
            r#"{"record":"run","id":"2030-01-31T10:00:00Z","at":"2030-01-31T10:00:00Z","ms":7,"commit":"c0ffee","#,
            r#""release":"0.1.0","machine":{"cpu":"8086","cores":1,"memory":640,"kernel":"1"},"busy":0.5,"partial":true}"#,
            "\n",
            r#"{"record":"result","program":"own/a+b","build":"ori-debug","metric":"run.clock","run":"2030-01-31T10:00:00Z","#,
            r#""value":1.5,"low":1.0,"high":2.0,"samples":3}"#,
            "\n",
        );
        assert_eq!(lines, expected);
        assert_eq!(from_lines(&lines).unwrap(), records);
    }
}
