//! One run: every program with every build, and the records that come out of it.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use jiff::{Timestamp, Unit};

use crate::files;
use crate::machine::{self, Load};
use crate::measure::{Bench, Measured};
use crate::ori::Ori;
use crate::programs::{self, PUBLISHED, Program};
use crate::records::{
    Build, BuildId, CompilerId, MetricId, Outcome, ProgramId, Record, Run, RunId, Samples, Task, Value, to_lines,
};
use crate::tables::{self, CLEAN, DEBUG, Step, Tables, WITH_STEPS};
use crate::tried::Tried;
use crate::turns::Turn;

/// What a run needs to know.
pub struct Wanted {
    /// The folder of this crate, with its tables and programs.
    pub folder: PathBuf,
    /// The name of that folder in the project.
    pub place: String,
    /// This crate's own program.
    pub launcher: PathBuf,
    /// The folder of the pinned Rust release.
    pub toolchain: PathBuf,
    pub ori: Ori,
    /// The commit that the ori was built from.
    pub commit: String,
    /// Only programs with one of these texts in their id or file. All of them if there is none.
    pub only: Vec<String>,
    /// For everything that the run writes. It is gone afterwards.
    pub scratch: PathBuf,
    /// Whoever measures on this machine holds the lock on this file.
    pub lock: PathBuf,
    /// The file for the records. Before others get their turn on the machine, it gets what was measured until then.
    pub out: PathBuf,
}

/// What came of a run.
#[derive(Debug)]
pub struct Ran {
    pub records: Vec<Record>,
    /// The programs of which nothing is known, because something went wrong around them, and what it was.
    pub failed: Vec<String>,
}

/// Measures all wanted programs that ori can build, one after the other, and says of the others why there is nothing to
/// measure. `say` gets a line about each.
pub fn run(wanted: &Wanted, say: &mut dyn FnMut(&str)) -> Result<Ran> {
    let tables = Tables::read(&wanted.folder)?;
    let tasks = tables::tasks(&wanted.folder.join(crate::import::TASKS))?;
    let tried = Tried::read(&wanted.folder.join(PUBLISHED))?;
    let mut programs = programs::all(&wanted.folder, &wanted.place, &tables.settings, &tasks, &tried)?;
    let all = programs.len();
    programs::choose(&mut programs, &wanted.only)?;

    files::empty(&wanted.scratch)?;
    let ori = wanted.scratch.join("ori");
    wanted.ori.put(&ori, &wanted.scratch.join("work"), say)?;
    let bench = Bench::new(&tables, &wanted.launcher, &wanted.toolchain, &ori, &wanted.scratch.join("work"))?;
    tried.holds_for(&bench.rustc()?)?;
    let frame = Frame::new(&tables, &bench, tasks, wanted, all)?;

    let mut turn = Turn::new(&wanted.lock, Duration::from_secs(tables.settings.turn_seconds));
    let mut load = Load::default();
    let mut done = vec![];
    let mut failed = vec![];
    for (at, program) in programs.iter().enumerate() {
        let mut save_failed = false;
        let measured = bench.measure(program, |round| {
            if turn.is_over() && !done.is_empty() {
                let text = to_lines(&frame.records(&done, &failed, &load));
                files::replace(&wanted.out, &text).inspect_err(|_| save_failed = true)?;
            }
            turn.go_on(say)?;
            load.during(round)
        });
        let measured = match measured {
            Ok(measured) => measured,
            // The records belong to the run. A failure to save them says nothing about this program.
            Err(error) if save_failed => {
                drop(turn);
                files::remove(&wanted.scratch)?;
                return Err(error);
            }
            Err(error) => {
                say(&format!("{:>4}/{} {:<60} cannot be measured: {error:#}", at + 1, programs.len(), program.id));
                failed.push(format!("{}: {error:#}", program.id));
                continue;
            }
        };
        if let Err(unlike) = compare_alike(&tables, &measured) {
            failed.push(format!("{}: {unlike}, and nothing was measured after it", program.id));
            break;
        }
        let (state, rounds, seconds) = (measured.state, measured.rounds, measured.spent.as_secs_f64());
        let why = measured.missing.iter().chain(&measured.others).map(String::as_str).collect::<Vec<_>>().join(", ");
        say(&format!(
            "{:>4}/{} {:<60} {state}, {rounds} rounds, {seconds:.1} s {why}",
            at + 1,
            programs.len(),
            program.id
        ));
        done.push((program, measured));
    }
    files::remove(&wanted.scratch)?;
    ensure!(!done.is_empty(), "nothing was measured:\n{}", failed.join("\n"));

    let records = frame.records(&done, &failed, &load);
    files::replace(&wanted.out, &to_lines(&records))?;
    Ok(Ran { records, failed })
}

/// What the records of a run say whatever comes of it.
struct Frame<'a> {
    tables: &'a Tables,
    builds: Vec<Build>,
    tasks: Vec<Task>,
    /// As it is before anything was measured.
    run: Run,
    /// How many programs there are, whether they are wanted or not.
    programs: usize,
}

impl Frame<'_> {
    fn new<'a>(
        tables: &'a Tables,
        bench: &Bench,
        tasks: Vec<Task>,
        wanted: &Wanted,
        programs: usize,
    ) -> Result<Frame<'a>> {
        let builds = builds(tables, bench)?;
        let ori = builds.iter().find(|build| build.compiler == CompilerId::Ori).context("no build is one of ori")?;
        let release = ori.version.split_whitespace().next().unwrap_or_default().to_string();
        let at = Timestamp::now().round(Unit::Second)?.to_string();
        let (id, commit, machine) = (RunId::from(at.clone()), wanted.commit.clone(), machine::describe()?);
        let run = Run { id, at, ms: 0, commit, release, machine, busy: 0.0, partial: false };
        Ok(Frame { tables, builds, tasks, run, programs })
    }

    /// All records of a run in which so much was measured until now, in an order in which they can be loaded.
    fn records(&self, done: &[(&Program, Measured)], failed: &[String], load: &Load) -> Vec<Record> {
        let (ms, partial) = (load.spent().as_millis() as u64, done.len() + failed.len() < self.programs);
        let run = Run { ms, busy: load.share(), partial, ..self.run.clone() };
        let mut records = vec![Record::Source(self.tables.settings.source.source.clone())];
        records.extend(self.tables.metrics.iter().cloned().map(Record::Metric));
        records.extend(self.builds.iter().cloned().map(Record::Build));
        records.extend(self.tasks.iter().cloned().map(Record::Task));
        records.extend(done.iter().map(|(program, measured)| Record::Program(about(program, measured))));
        let results = |(program, measured): &(&Program, Measured)| results(self.tables, &program.id, measured, &run.id);
        let results: Vec<Record> = done.iter().flat_map(results).collect();
        records.push(Record::Run(run));
        records.extend(results);
        records
    }
}

fn builds(tables: &Tables, bench: &Bench) -> Result<Vec<Build>> {
    let build = |build: &tables::Build| {
        let flags = bench.flags(build, &build.stay)?;
        let version = bench.version(build)?;
        let tables::Build { id, compiler, profile, against, note, .. } = build;
        // Only ori's figures are held against others.
        let against = against.as_ref().filter(|_| *compiler == CompilerId::Ori).cloned();
        Ok(Build {
            id: id.clone(),
            compiler: *compiler,
            profile: *profile,
            version,
            flags,
            against,
            note: note.clone(),
        })
    };
    tables.builds.iter().map(build).collect()
}

/// Refuses a comparison that flatters one of two builds without a word about it: a program that holds debug information
/// beside one that holds none, or a step that only the build takes that it is compared with and that its note does not
/// name.
fn compare_alike(tables: &Tables, measured: &Measured) -> Result<()> {
    let is_debuggable = |build: &BuildId| {
        let sizes = measured.samples.get(build)?.get(&MetricId::from(DEBUG))?;
        Some(sizes.iter().any(|bytes| *bytes > 0.0))
    };
    let steps = |build: &BuildId| -> Vec<&Step> {
        let samples = measured.samples.get(build);
        let is_taken = |step: &&Step| {
            samples.is_some_and(|samples| samples.contains_key(&MetricId::from(format!("{CLEAN}.{}", step.id))))
        };
        tables.steps.iter().filter(is_taken).collect()
    };
    for build in &tables.builds {
        let Some(against) = &build.against else { continue };
        let own = steps(&build.id);
        // One that tells nothing about any step has not said that it leaves one out.
        for step in steps(against).into_iter().filter(|_| !own.is_empty()) {
            let is_told = build.note.as_ref().is_some_and(|note| note.contains(&step.title));
            ensure!(
                is_told || own.iter().any(|other| other.id == step.id),
                "{} has no time for {}, which {against} has, and its note does not say so",
                build.id,
                step.title
            );
        }
        let (Some(this), Some(other)) = (is_debuggable(&build.id), is_debuggable(against)) else { continue };
        let holder = if this { &build.id } else { against };
        ensure!(
            this == other,
            "{} is compared with {against}, but only {holder} writes debug information. Let the table of builds name \
             one that does the same work",
            build.id
        );
    }
    Ok(())
}

fn about(program: &Program, measured: &Measured) -> crate::records::Program {
    crate::records::Program {
        id: program.id.clone(),
        task: program.task.clone(),
        origin: program.origin,
        file: program.file.clone(),
        url: program.url.clone(),
        lines: program.lines,
        state: measured.state,
        missing: measured.missing.clone(),
    }
}

/// One record for each figure that the table of metrics asks for and that could be measured.
fn results(tables: &Tables, program: &ProgramId, measured: &Measured, run: &RunId) -> Vec<Record> {
    let mut results = vec![];
    for (build, samples) in &measured.samples {
        let figures = figures(&tables.steps, samples);
        for metric in &tables.metrics {
            results.extend(figures.get(&metric.id).map(|value| {
                let (program, build, metric) = (program.clone(), build.clone(), metric.id.clone());
                Record::Result(Outcome { program, build, metric, run: run.clone(), value: *value })
            }));
        }
    }
    results
}

/// What the samples of one program with one build come to.
fn figures(steps: &[Step], samples: &Samples) -> BTreeMap<MetricId, Value> {
    let figure = |(metric, samples): (&MetricId, &Vec<f64>)| Some((metric.clone(), Value::of(samples)?));
    let mut figures = samples.iter().filter_map(figure).collect();
    for what in WITH_STEPS {
        add_up(what, steps, &mut figures);
    }
    figures
}

/// Lets the steps of a build come to the time that is shown for the whole. The middle of each can be from another round, so
/// they do not do that by themselves: the one that is left over takes what the others leave. Should these come to more
/// than the whole, each of them is less by the same share.
fn add_up(what: &str, steps: &[Step], figures: &mut BTreeMap<MetricId, Value>) {
    let id = |quantity: &str| MetricId::from(format!("{what}.{quantity}"));
    let left_over = steps.iter().find(|step| step.passes.is_empty()).map(|step| id(&step.id));
    let whole = figures.get(&id("clock")).map(|clock| clock.value);
    let (Some(left_over), Some(whole)) = (left_over, whole) else { return };
    // Without it, some step has no time that is known, and the others cannot come to the whole.
    let Some(rest) = figures.remove(&left_over) else { return };
    let named: Vec<MetricId> = steps.iter().map(|step| id(&step.id)).filter(|id| figures.contains_key(id)).collect();
    let sum = |figures: &BTreeMap<MetricId, Value>| named.iter().map(|id| figures[id].value).sum::<f64>();
    let share = whole / sum(figures);
    if share < 1.0 {
        for (_, step) in figures.iter_mut().filter(|(id, _)| named.contains(id)) {
            *step = step.cut_to(share);
        }
    }
    let rest = rest.with((whole - sum(figures)).max(0.0));
    figures.insert(left_over, rest);
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::records::State;

    /// What a run records of a build that has these samples.
    fn recorded(samples: Samples) -> BTreeMap<String, Value> {
        let tables = Tables::read(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
        let samples = [("ori-debug".into(), samples)].into();
        let (missing, others) = (vec![], vec![]);
        let measured = Measured { state: State::Possible, missing, rounds: 0, spent: Duration::ZERO, samples, others };
        let figure = |record| match record {
            Record::Result(Outcome { metric, value, .. }) => (metric.to_string(), value),
            other => panic!("this is no figure: {other:?}"),
        };
        results(&tables, &"a+b".into(), &measured, &"now".into()).into_iter().map(figure).collect()
    }

    /// The same for rounds that each took so long on the whole and so long for two of the steps.
    fn of_rounds(rounds: &[[f64; 3]]) -> BTreeMap<String, Value> {
        let mut samples = Samples::new();
        for what in WITH_STEPS {
            for [whole, types, linking] in rounds {
                let rest = (whole - types - linking).max(0.0);
                for (quantity, time) in SHOWN.into_iter().zip([*whole, *types, *linking, rest]) {
                    samples.entry(format!("{what}.{quantity}").into()).or_default().push(time);
                }
            }
        }
        recorded(samples)
    }

    /// The whole and its steps.
    const SHOWN: [&str; 4] = ["clock", "types", "linking", "everything-else"];

    /// In each round they do, but the middles are from different rounds.
    #[test]
    fn the_steps_that_are_shown_come_to_the_whole_that_is_shown() {
        let cases: [(&[[f64; 3]], [f64; 4]); 5] = [
            // The middle of what is left over in each round would be 40, and all together 120.
            (&[[100.0, 50.0, 10.0], [110.0, 60.0, 40.0], [130.0, 20.0, 30.0]], [110.0, 50.0, 30.0, 30.0]),
            (&[[100.0, 50.0, 10.0], [120.0, 71.0, 4.0]], [110.0, 60.5, 7.0, 42.5]),
            (&[[8.123, 2.001, 3.004]], [8.123, 2.001, 3.004, 3.118]),
            // More than the whole.
            (&[[10.0, 12.0, 8.0]], [10.0, 6.0, 4.0, 0.0]),
            (&[[10.0, 8.0, 5.0], [10.0, 8.0, 5.0], [10.0, 8.0, 5.0]], [10.0, 6.153, 3.846, 0.001]),
        ];
        for (rounds, expected) in cases {
            let figures = of_rounds(rounds);
            for what in WITH_STEPS {
                let [whole, types, linking, rest] = SHOWN.map(|quantity| figures[&format!("{what}.{quantity}")].value);
                assert_eq!([whole, types, linking, rest], expected, "{rounds:?}");
                assert!((whole - types - linking - rest).abs() < 1e-9, "{rounds:?}");
            }
        }
    }

    /// Where the middle lies outside of what was left over in any round, it is the least or the most itself.
    #[test]
    fn the_least_and_the_most_lie_around_what_is_shown() {
        let rest = |rounds: &[[f64; 3]]| of_rounds(rounds)["compile.clean.everything-else"];
        let value = |value, low, high| Value { value, low, high, samples: 3 };
        let usual = [[100.0, 50.0, 10.0], [110.0, 60.0, 40.0], [130.0, 20.0, 30.0]];
        assert_eq!(rest(&usual), value(30.0, 10.0, 80.0));
        let larger = [[100.0, 10.0, 10.0], [200.0, 150.0, 10.0], [210.0, 20.0, 150.0]];
        assert_eq!(rest(&larger), value(170.0, 40.0, 170.0));
        let smaller = [[100.0, 60.0, 0.0], [110.0, 60.0, 20.0], [100.0, 0.0, 30.0]];
        assert_eq!(rest(&smaller), value(20.0, 20.0, 70.0));
    }

    /// Nothing is worked out for a step whose time nobody knows, and nothing that goes on beside the steps is one of them.
    #[test]
    fn only_steps_that_are_all_known_are_made_to_add_up() {
        let as_they_are = |given: &[(&str, f64)]| {
            let known = recorded(given.iter().map(|(id, time)| (MetricId::from(*id), vec![*time])).collect());
            let known: Vec<(&str, f64)> = known.iter().map(|(id, value)| (id.as_str(), value.value)).collect();
            assert_eq!(known, given);
        };
        as_they_are(&[("compile.clean.clock", 10.0), ("compile.clean.types", 12.0)]);
        as_they_are(&[("compile.clean.everything-else", 1.0), ("compile.clean.types", 12.0)]);
        as_they_are(&[("compile.clean-beside.llvm", 9.0), ("compile.clean.clock", 10.0), ("run.clock", 1.0)]);
        // LLVM's time would leave nothing over.
        as_they_are(&[
            ("compile.clean-beside.llvm", 9.0),
            ("compile.clean.clock", 10.0),
            ("compile.clean.everything-else", 4.0),
            ("compile.clean.types", 6.0),
        ]);
    }
}
