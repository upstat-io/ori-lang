//! The tables beside this crate: what is measured, with which builds, and how often.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::counters;
use crate::launch::Limits;
use crate::records::{Better, BuildId, CompilerId, Group, Metric, MetricId, Profile, Source, Task};
use crate::threads::THREADS;

/// Everything the tables say.
pub struct Tables {
    pub settings: Settings,
    pub compilers: Vec<Compiler>,
    pub builds: Vec<Build>,
    /// What a build consists of. Together they are the whole of it.
    pub steps: Vec<Step>,
    /// What goes on beside the steps, on other threads. It is no part of their sum.
    pub beside: Vec<Step>,
    /// Those of the table, and one for each step of each build whose steps are taken.
    pub metrics: Vec<Metric>,
}

/// How a run goes, as settings.toml says it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub rounds: usize,
    /// The same for a program that solves no task.
    pub rounds_alone: usize,
    pub enough_seconds: u64,
    pub turn_seconds: u64,
    pub compiling: Limits,
    pub running: Limits,
    pub elsewhere: Elsewhere,
    pub source: Collection,
    pub large: Large,
}

/// How a run on another machine goes.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Elsewhere {
    pub folder: String,
}

/// Where the published programs come from, and which of them are taken.
#[derive(Debug, Deserialize)]
pub struct Collection {
    #[serde(flatten)]
    pub source: Source,
    pub first: char,
    pub last: char,
    pub language: String,
    pub editions: Vec<String>,
    /// The programs that end with an error on purpose.
    #[serde(default)]
    pub failing: BTreeSet<String>,
}

/// How the large program is made.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Large {
    pub lines: usize,
    /// The programs that are part of it and never run in it.
    pub only_built: BTreeSet<String>,
}

/// One of the compilers, and how it is started.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Compiler {
    pub id: CompilerId,
    pub program: String,
    #[serde(default)]
    pub arguments: Vec<String>,
}

/// A compiler with its flags, as builds.toml names it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Build {
    pub id: BuildId,
    pub compiler: CompilerId,
    pub profile: Profile,
    pub flags: Vec<String>,
    /// Flags for a build that keeps a cache. Without any, the compiler has none.
    #[serde(default)]
    pub cache: Vec<String>,
    /// Flags with which the compiler stays after a build and waits until it is asked for the next one. With any, what
    /// follows its first build is measured, and the program that comes out of that one. Without any, it starts anew for
    /// each.
    #[serde(default)]
    pub stay: Vec<String>,
    /// Whether only programs that stand for themselves are built with it, as the large one does.
    #[serde(default)]
    pub alone: bool,
    /// What is called for it in the place of the compiler's own program, such as the same compiler in another release.
    pub program: Option<String>,
    /// The build of rustc that shows how the programs of this one have to behave. The figures of a build of ori are
    /// compared with those of that one. A build without this is one of those that show it.
    pub against: Option<BuildId>,
    /// What has to be known to read its figures, in one sentence.
    pub note: Option<String>,
}

/// A part of a build that the compiler gives a time for.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub id: String,
    pub title: String,
    /// The passes that belong to it. Without any, it is what the other steps leave over.
    pub passes: Vec<String>,
    /// What else has to be known to read its figures, in one sentence.
    pub note: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Metrics {
    metric: Vec<Metric>,
    step: Vec<Step>,
    #[serde(default)]
    beside: Vec<Step>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Builds {
    compiler: Vec<Compiler>,
    build: Vec<Build>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tasks {
    task: Vec<Task>,
}

/// What a build is made for, with how its figures begin and what they are called.
const BUILDS: &[(&str, &str)] = &[
    (CLEAN, "Clean build"),
    (AGAIN, "Second build without a change"),
    (CHANGED, "Build after a change to one function"),
];
/// Building with nothing kept from before.
pub(crate) const CLEAN: &str = "compile.clean";
/// Building once more what has not changed.
pub(crate) const AGAIN: &str = "compile.again";
/// Building once more after one function has changed.
pub(crate) const CHANGED: &str = "compile.changed";
/// Starting the compiler with nothing to build.
pub(crate) const START: &str = "compile.start";
/// Running the program that came out.
pub(crate) const RUN: &str = "run";
/// The builds whose steps are taken.
pub(crate) const WITH_STEPS: &[&str] = &[CLEAN, CHANGED];
/// What stands behind the name of such a build where a figure tells what goes on beside its steps.
pub(crate) const BESIDE: &str = "-beside";

/// How many lines a clean build gets through in a second.
pub(crate) const LINES_PER_SECOND: &str = "compile.clean.lines-per-second";
/// How large the cache is after the first build that fills it.
pub(crate) const CACHE: &str = "compile.kept.cache";
/// How large all files are that a clean build leaves behind.
pub(crate) const FILES: &str = "compile.kept.files";
/// Whether two builds of the same source give the same bytes.
pub(crate) const SAME: &str = "program.same";
/// How much of the program only a debugger reads.
pub(crate) const DEBUG: &str = "program.debug";
/// The rest of what can be measured. Everything else is taken of a process, see [`counters::quantities`].
const OTHERS: &[&str] =
    &[LINES_PER_SECOND, CACHE, FILES, SAME, DEBUG, "program.size", "program.code", "program.data", "run.start"];

/// The files that hold them.
pub(crate) const TABLES: [&str; 3] = ["settings.toml", "builds.toml", "metrics.toml"];

impl Tables {
    /// Reads all three, and refuses what does not fit together.
    pub fn read(folder: &Path) -> Result<Tables> {
        let [settings, builds, metrics] = TABLES.map(|name| folder.join(name));
        let settings: Settings = read(&settings)?;
        let Builds { compiler: compilers, build: builds } = read(&builds)?;
        let Metrics { metric: mut metrics, step: steps, beside } = read(&metrics)?;
        metrics.extend(steps.iter().flat_map(|step| metrics_of(step, "")));
        metrics.extend(beside.iter().flat_map(|step| metrics_of(step, BESIDE)));
        let metrics = metrics.into_iter().map(told_in_full).collect();
        let tables = Tables { settings, compilers, builds, steps, beside, metrics };
        tables.check()?;
        Ok(tables)
    }

    /// Refuses what would otherwise only show as something missing in the results.
    fn check(&self) -> Result<()> {
        ensure!(
            self.settings.rounds.min(self.settings.rounds_alone) >= 2,
            "at least two rounds are needed to tell whether a build gives the same bytes again"
        );
        let mut seen = BTreeSet::new();
        for metric in &self.metrics {
            ensure!(seen.insert(&metric.id), "the metric {} is there twice", metric.id);
            ensure!(self.is_measured(&metric.id), "nothing measures {}", metric.id);
        }
        self.check_steps()?;
        let mut seen = BTreeMap::new();
        for build in &self.builds {
            self.compiler(build)?;
            // Only the rustc whose version a run names can show how a program has to behave.
            let shows_it = build.compiler == CompilerId::Rustc && build.program.is_none() && !build.alone;
            let is_partner = |other: &&Build| other.against.is_none() && other.profile == build.profile;
            let partner = build.against.as_ref().and_then(|id| seen.get(id).copied()).filter(is_partner);
            // It has to come before, since its program is the first to run.
            ensure!(
                partner.is_some() || shows_it && build.against.is_none(),
                "{} has to name a build in `against` that is made of all programs by the pinned rustc, is compared with \
                 none itself, has the same profile and comes before it",
                build.id
            );
            ensure!(
                build.stay.is_empty() || self.anew(build).is_some_and(|other| seen.contains_key(&other.id)),
                "{} has to come after a build that does not stay and is the same in everything else",
                build.id
            );
            ensure!(seen.insert(&build.id, build).is_none(), "the build {} is there twice", build.id);
        }
        Ok(())
    }

    /// Refuses steps that cannot add up to the whole: a pass that would count twice, or more than one step for what is left.
    fn check_steps(&self) -> Result<()> {
        let mut seen = BTreeSet::new();
        for step in self.steps.iter().chain(&self.beside) {
            for pass in &step.passes {
                ensure!(seen.insert(pass), "the pass {pass} would count twice, for {} as well", step.id);
            }
        }
        let is_left_over = |step: &&Step| step.passes.is_empty();
        let left_over = self.steps.iter().filter(is_left_over).count();
        ensure!(left_over <= 1, "{left_over} steps name no passes, but only one can be what the others leave over");
        let nothing = self.beside.iter().find(is_left_over);
        ensure!(
            nothing.is_none(),
            "{} goes on beside the steps and names no passes",
            nothing.map_or("", |step| &step.id)
        );
        Ok(())
    }

    /// For a build whose compiler stays, the same one by a compiler that starts anew each time.
    pub(crate) fn anew(&self, build: &Build) -> Option<&Build> {
        let what = |build: &Build| (build.compiler, build.profile, build.flags.clone(), build.against.clone());
        let is_same = |other: &&Build| other.stay.is_empty() && what(other) == what(build);
        self.builds.iter().filter(|_| !build.stay.is_empty()).find(is_same)
    }

    fn is_measured(&self, id: &MetricId) -> bool {
        let id = id.as_str();
        let of_process = |(what, quantity): (&str, &str)| {
            let is_process = [START, RUN].contains(&what) || BUILDS.iter().any(|(build, _)| *build == what);
            let (build, steps) = match what.strip_suffix(BESIDE) {
                Some(build) => (build, &self.beside),
                None => (what, &self.steps),
            };
            let is_step = WITH_STEPS.contains(&build) && steps.iter().any(|step| step.id == quantity);
            let is_inside = is_step || WITH_STEPS.contains(&what) && quantity == THREADS;
            is_inside || is_process && counters::quantities().any(|known| known == quantity)
        };
        OTHERS.contains(&id) || id.rsplit_once('.').is_some_and(of_process)
    }

    /// The compiler that a build is made with.
    pub(crate) fn compiler(&self, build: &Build) -> Result<&Compiler> {
        let found = self.compilers.iter().find(|compiler| compiler.id == build.compiler);
        found.with_context(|| format!("there is no compiler for the build {}", build.id))
    }

    /// The events that the processor has to count to get the figures that begin this way.
    pub(crate) fn events(&self, what: &str) -> Vec<String> {
        let quantity = |metric: &Metric| metric.id.as_str().strip_prefix(what)?.strip_prefix('.').map(str::to_string);
        self.metrics.iter().filter_map(quantity).filter(|quantity| counters::is_event(quantity)).collect()
    }
}

/// How the step without passes gets its figures.
const LEFT_OVER: &str = "What the figures of all other steps leave over of the wall-clock time, so that together they \
                         come to it. Should the others come to more than that, each of them is less by the same share.";

/// The figures that a step gives, or one that goes on beside them.
fn metrics_of(step: &Step, beside: &str) -> impl Iterator<Item = Metric> {
    let source = match step.passes.as_slice() {
        [] => LEFT_OVER.to_string(),
        passes => {
            let passes = passes.join(", ");
            format!("The compiler's own times for {passes}, from builds that are asked for them with -Z time-passes.")
        }
    };
    let how = [source].into_iter().chain(step.note.clone()).collect::<Vec<_>>().join(" ");
    BUILDS.iter().filter(|(what, _)| WITH_STEPS.contains(what)).map(move |(what, title)| Metric {
        id: format!("{what}{beside}.{}", step.id).into(),
        title: format!("{title}: {}", step.title),
        group: Group::Compiling,
        unit: "ms".into(),
        better: Better::Lower,
        exact: false,
        how: how.clone(),
        counts_from: None,
    })
}

/// What is said of how a figure is taken, and which programs do not count.
fn told_in_full(metric: Metric) -> Metric {
    let Some(least) = metric.counts_from else { return metric };
    let who = format!("A program that takes less than {least} {} with Ori doesn't count", metric.unit);
    let how = format!("{} {who}: that is how long the system needs to start any program.", metric.how);
    Metric { how, ..metric }
}

/// Refuses names in a list of the settings that no program has, such as one that is misspelled. They would say something
/// about nothing, and nobody would notice.
pub(crate) fn all_there<'a>(
    list: &str,
    names: &BTreeSet<String>,
    programs: impl IntoIterator<Item = &'a String>,
) -> Result<()> {
    let programs: BTreeSet<&String> = programs.into_iter().collect();
    let unknown: Vec<&str> = names.iter().filter(|name| !programs.contains(name)).map(String::as_str).collect();
    ensure!(
        unknown.is_empty(),
        "no program has these names, which the settings list as {list}: {}",
        unknown.join(", ")
    );
    Ok(())
}

/// The tasks, as the import has written them.
pub fn tasks(file: &Path) -> Result<Vec<Task>> {
    read(file).map(|Tasks { task }| task)
}

/// Reads one table.
pub(crate) fn read<T: DeserializeOwned>(file: &Path) -> Result<T> {
    let text = std::fs::read_to_string(file).with_context(|| format!("cannot read {}", file.display()))?;
    toml::from_str(&text).with_context(|| format!("{} is not valid", file.display()))
}

/// Puts what the names in braces stand for in their place.
pub(crate) fn fill(text: &str, names: &BTreeMap<&str, String>) -> String {
    names.iter().fold(text.to_string(), |text, (name, value)| text.replace(&format!("{{{name}}}"), value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real() -> Tables {
        Tables::read(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    #[test]
    fn the_tables_are_valid() {
        let tables = real();
        let ids: Vec<_> = tables.metrics.iter().map(|metric| metric.id.as_str()).collect();
        assert!(ids.contains(&"compile.clean.clock") && ids.contains(&"compile.changed.types"));
        assert!(!ids.contains(&"compile.again.types"));
        assert_eq!(tables.events(CLEAN), ["instructions"]);
        assert_eq!(tables.events(RUN), ["instructions", "cycles", "branch-misses", "cache-misses"]);
    }

    /// Its programs would show how ori's have to behave, and nobody has asked for that.
    #[test]
    fn only_the_pinned_rustc_shows_how_a_program_has_to_behave() {
        let place = |tables: &Tables, id: &str| tables.builds.iter().position(|build| build.id.as_str() == id).unwrap();
        let refused = |change: fn(&mut Build), id: &str| {
            let mut tables = real();
            let place = place(&tables, id);
            change(&mut tables.builds[place]);
            tables.check().unwrap_err().to_string()
        };
        let another = "rustc-debug-cranelift";
        let why = "has to name a build in `against` that is made of all programs by the pinned rustc";
        assert!(refused(|build| build.against = None, another).starts_with(&format!("{another} {why}")));
        assert!(refused(|build| build.against = None, "rustc-debug-parallel").contains(why));
        assert!(refused(|build| build.against = Some("rustc-debug-cranelift".into()), "ori-debug").contains(why));
        assert!(refused(|build| build.against = Some("rustc-release".into()), another).contains(why));
        // One that is not there when it is needed.
        assert!(refused(|build| build.against = Some("ori-debug".into()), another).contains(why));
    }

    #[test]
    fn a_single_round_is_refused() {
        for (rounds, rounds_alone) in [(1, 2), (2, 1)] {
            let mut tables = real();
            (tables.settings.rounds, tables.settings.rounds_alone) = (rounds, rounds_alone);
            assert!(tables.check().unwrap_err().to_string().starts_with("at least two rounds are needed"));
        }
    }

    #[test]
    fn times_and_sizes_have_their_units() {
        let is_time = |id: &str| ["clock", "processor", "start"].iter().any(|end| id.ends_with(end));
        for metric in real().metrics {
            if is_time(metric.id.as_str()) {
                assert_eq!(metric.unit, "ms", "{}", metric.id);
            }
            if metric.id.as_str().ends_with("memory") {
                assert_eq!(metric.unit, "bytes", "{}", metric.id);
            }
        }
    }

    #[test]
    fn what_has_to_be_known_of_a_step_stands_with_each_of_its_figures() {
        let how = |passes: &[&str], note: Option<&str>| {
            metrics_of(&step("x", passes, note), "").map(|metric| metric.how).collect::<Vec<_>>()
        };
        assert_eq!(how(&[], None), [LEFT_OVER; 2]);
        assert_eq!(how(&[], Some("It is small.")), vec![format!("{LEFT_OVER} It is small."); 2]);
        let source = "The compiler's own times for a, b, from builds that are asked for them with -Z time-passes.";
        assert_eq!(how(&["a", "b"], None), [source; 2]);
    }

    fn step(id: &str, passes: &[&str], note: Option<&str>) -> Step {
        let passes = passes.iter().map(|pass| pass.to_string()).collect();
        Step { id: id.into(), title: id.into(), passes, note: note.map(str::to_string) }
    }

    #[test]
    fn what_is_said_of_a_figure_names_the_programs_that_do_not_count() {
        let metric = metrics_of(&step("x", &[], None), "").next().unwrap();
        assert_eq!(told_in_full(metric.clone()), metric);
        let told = told_in_full(Metric { how: "Taken.".into(), counts_from: Some(1.0), ..metric });
        let who = "A program that takes less than 1 ms with Ori doesn't count";
        assert_eq!(told.how, format!("Taken. {who}: that is how long the system needs to start any program."));
    }

    /// Whoever adds up all times of a build that are shown gets the whole.
    #[test]
    fn what_goes_on_beside_the_steps_does_not_look_like_one() {
        let tables = real();
        let begins = |what: &str| {
            let is_time = |metric: &&Metric| metric.unit == "ms" && metric.id.as_str().starts_with(what);
            tables.metrics.iter().filter(is_time).map(|metric| metric.id.to_string()).collect::<BTreeSet<_>>()
        };
        for what in WITH_STEPS {
            let steps = tables.steps.iter().map(|step| step.id.as_str());
            let expected = steps.chain(["clock", "processor"]).map(|id| format!("{what}.{id}")).collect();
            assert_eq!(begins(&format!("{what}.")), expected);
            assert_eq!(begins(&format!("{what}{BESIDE}.")), [format!("{what}{BESIDE}.llvm")].into());
        }
    }

    #[test]
    fn steps_that_cannot_add_up_are_refused() {
        let with = |change: &dyn Fn(&mut Tables)| {
            let mut tables = real();
            change(&mut tables);
            tables.check().unwrap_err().to_string()
        };
        let twice = "the pass link would count twice, for more as well";
        assert_eq!(with(&|tables| tables.steps.push(step("more", &["link"], None))), twice);
        assert_eq!(with(&|tables| tables.beside.push(step("more", &["link"], None))), twice);
        assert_eq!(
            with(&|tables| tables.steps.push(step("more", &["new", "new"], None))),
            twice.replace("link", "new")
        );
        let left_over = "2 steps name no passes, but only one can be what the others leave over";
        assert_eq!(with(&|tables| tables.steps.push(step("more", &[], None))), left_over);
        let nothing = "more goes on beside the steps and names no passes";
        assert_eq!(with(&|tables| tables.beside.push(step("more", &[], None))), nothing);
    }

    #[test]
    fn a_metric_that_nothing_measures_is_refused() {
        let mut tables = real();
        assert!(tables.check().is_ok());
        for unknown in [
            "run.luck",
            "compile.clean.start",
            "compile.again.types",
            "compile.again.threads",
            "compile.start.types",
            "luck",
            "luck.clock",
        ] {
            let mut metric = tables.metrics[0].clone();
            metric.id = unknown.into();
            tables.metrics.push(metric);
            assert_eq!(tables.check().unwrap_err().to_string(), format!("nothing measures {unknown}"));
            tables.metrics.pop();
        }
        tables.metrics.push(tables.metrics[0].clone());
        assert!(tables.check().unwrap_err().to_string().ends_with("is there twice"));
    }

    #[test]
    fn every_build_of_ori_names_one_of_rustc_that_does_the_same_work() {
        let place = |tables: &Tables, id: &str| tables.builds.iter().position(|build| build.id == id.into()).unwrap();
        let with = |change: &dyn Fn(&mut Tables)| {
            let mut tables = real();
            // One that stays rests on the same build by a compiler that starts anew, and would follow each change to it.
            tables.builds.retain(|build| build.stay.is_empty());
            change(&mut tables);
            tables.check().map_err(|error| error.to_string())
        };
        let against = |of: &'static str, other: Option<&'static str>| {
            with(&move |tables| {
                let at = place(tables, of);
                tables.builds[at].against = other.map(BuildId::from);
            })
        };
        assert_eq!(against("ori-debug", Some("rustc-debug")), Ok(()));
        for other in [None, Some("rustc-release"), Some("ori-debug"), Some("ori-release"), Some("none")] {
            assert!(against("ori-debug", other).unwrap_err().starts_with("ori-debug has to name a build"), "{other:?}");
        }
        // Two builds of ori say nothing about rustc.
        let second = with(&|tables| {
            let mut build = tables.builds[place(tables, "ori-debug")].clone();
            (build.id, build.against) = ("ori-second".into(), Some("ori-debug".into()));
            tables.builds.push(build);
        });
        assert!(second.unwrap_err().starts_with("ori-second has to name a build"));
        let own = against("rustc-release", Some("rustc-debug")).unwrap_err();
        assert!(own.starts_with("rustc-release has to name a build"), "{own}");
        // One that builds fewer programs leaves the others without a word on how they have to be.
        let fewer = with(&|tables| {
            let at = place(tables, "rustc-debug-plain");
            tables.builds[at].alone = true;
        });
        assert!(fewer.unwrap_err().starts_with("rustc-debug-plain has to name a build"));
        // The program that shows how it has to be is built and run first.
        assert!(with(&|tables| tables.builds.reverse()).unwrap_err().contains("comes before it"));
        assert!(with(&|tables| tables.builds.push(tables.builds[0].clone())).unwrap_err().ends_with("is there twice"));
    }

    /// What cannot be built anew is not tried with a compiler that stays, so the table has to say which build that is.
    #[test]
    fn a_build_that_stays_follows_the_same_one_that_starts_anew() {
        let with = |at_end: bool, change: &dyn Fn(&mut Build)| {
            let mut tables = real();
            tables.builds.retain(|build| build.stay.is_empty());
            let mut build = tables.builds.iter().find(|build| build.id == "ori-debug".into()).unwrap().clone();
            (build.id, build.stay) = ("ori-stays".into(), vec!["--stay".into()]);
            change(&mut build);
            let at = if at_end { tables.builds.len() } else { 2 };
            tables.builds.insert(at, build.clone());
            let anew = tables.anew(&build).map(|build| build.id.to_string());
            (tables.check().map_err(|error| error.to_string()), anew)
        };
        assert_eq!(with(true, &|_| {}), (Ok(()), Some("ori-debug".to_string())));
        let refused = "ori-stays has to come after a build that does not stay and is the same in everything else";
        let refused = || Err(refused.to_string());
        assert_eq!(with(true, &|build| build.flags.push("-O".into())), (refused(), None));
        assert_eq!(with(false, &|_| {}), (refused(), Some("ori-debug".to_string())));
        // The others are not like any other build.
        assert_eq!(with(true, &|build| build.stay.clear()), (Ok(()), None));
    }

    #[test]
    fn names_in_braces_are_filled_in() {
        let names = BTreeMap::from([("cache", "/x/cache".to_string()), ("ori", "/bin/ori".to_string())]);
        assert_eq!(fill("incremental={cache}", &names), "incremental=/x/cache");
        assert_eq!(fill("{ori}", &names), "/bin/ori");
        assert_eq!(fill("{other}", &names), "{other}");
    }
}
