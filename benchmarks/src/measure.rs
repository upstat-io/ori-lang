//! Builds one program with every build and runs it, round after round.

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result, ensure};

use crate::judge::{Behaviour, Judge, Seen, Start};
use crate::launch::{Limits, Order, Way};
use crate::messages::{Reasons, Said};
use crate::outcome::{End, Figures, Report};
use crate::process::{Launcher, Ran, held_to_limits};
use crate::programs::Program;
use crate::records::{BuildId, CompilerId, MetricId, Samples, State};
use crate::stay::Turn;
use crate::tables::{
    self, AGAIN, BESIDE, Build, CACHE, CHANGED, CLEAN, FILES, LINES_PER_SECOND, RUN, SAME, START, Tables,
};
use crate::threads::THREADS;
use crate::{files, sandbox, source};

/// What a build is measured for.
#[derive(Clone, Copy)]
enum Look {
    /// For the whole of it, which nothing may slow down.
    Whole,
    /// For what goes on inside: how long each pass takes, and how many threads there are.
    Inside,
}

impl Look {
    /// What a compiler is asked for so that it can be seen.
    fn flags(self) -> &'static [&'static str] {
        match self {
            Look::Whole => &[],
            Look::Inside => &["-Z", "time-passes", "-Z", "time-passes-format=json"],
        }
    }
}

/// How many changes to a program are tried until one of them gives a valid program again.
const TRIES: usize = 5;

/// A place where programs are built and run, one after the other.
pub struct Bench<'a> {
    tables: &'a Tables,
    /// What the names in the table of builds stand for.
    names: BTreeMap<&'static str, String>,
    launcher: Launcher,
    /// Holds everything of the program at hand.
    folder: PathBuf,
}

/// What came of one program.
pub struct Measured {
    pub state: State,
    pub missing: Vec<String>,
    /// None for a program that is not worth measuring.
    pub rounds: usize,
    /// How long all rounds took together.
    pub spent: Duration,
    /// Only those of builds that did what they should.
    pub samples: BTreeMap<BuildId, Samples>,
    /// What speaks against builds by another rustc than the pinned one or in another way. That says nothing about ori.
    pub others: Vec<String>,
}

/// What came of calling a compiler once.
struct Compiled {
    /// `None` if there is no program.
    figures: Option<Figures>,
    said: Said,
    end: Option<End>,
}

impl Compiled {
    /// Its figures and its words, or why there is no program where there has to be one.
    fn worked(self, start: Start) -> Result<(Figures, Said), Stop> {
        match self.figures {
            Some(figures) => Ok((figures, self.said)),
            None => Err(Stop::Refused(start, self.said.reasons(self.end))),
        }
    }
}

/// Why a series of builds breaks off.
enum Stop {
    /// The compiler stumbles over a program that it built before.
    Refused(Start, Reasons),
    /// Nothing can be said about the compiler.
    Failed(anyhow::Error),
}

impl<E: Into<anyhow::Error>> From<E> for Stop {
    fn from(error: E) -> Stop {
        Stop::Failed(error.into())
    }
}

/// What is known about one build, from round to round.
#[derive(Default)]
struct Taken {
    samples: Samples,
    program: Option<Vec<u8>>,
    is_same: Option<bool>,
    /// The program after a change, as it ran last.
    changed: Option<Vec<u8>>,
}

impl Taken {
    fn all(&mut self, what: &str, figures: &Figures) {
        for (quantity, value) in figures {
            self.one(&format!("{what}.{quantity}"), *value);
        }
    }

    fn one(&mut self, metric: &str, value: f64) {
        self.samples.entry(metric.into()).or_default().push(value);
    }

    fn last(&self, metric: &str) -> Option<f64> {
        self.samples.get(&MetricId::from(metric))?.last().copied()
    }

    /// Everything that the file of a program says about itself.
    fn program(&mut self, bytes: Vec<u8>) {
        self.one("program.size", bytes.len() as f64);
        for (part, size) in files::parts(&bytes) {
            self.one(&format!("program.{part}"), size);
        }
        if let Some(before) = &self.program {
            self.is_same = Some(self.is_same != Some(false) && *before == bytes);
        }
        self.program = Some(bytes);
    }

    /// How long the program kept the processor busy when it ran last, in whole seconds.
    fn seconds(&self) -> u64 {
        (self.last("run.processor").unwrap_or(0.0) / 1e3).ceil() as u64
    }

    fn samples(mut self) -> Samples {
        let same = self.is_same.map(|is_same| (MetricId::from(SAME), vec![f64::from(is_same)]));
        self.samples.extend(same);
        self.samples
    }
}

impl<'a> Bench<'a> {
    /// `launcher` is this crate's own program. Everything in the folder is lost.
    pub fn new(tables: &'a Tables, launcher: &Path, toolchain: &Path, ori: &Path, folder: &Path) -> Result<Bench<'a>> {
        files::empty(folder)?;
        let toolchains = toolchain.parent().context("the toolchain lies in no folder")?;
        let names = [
            ("toolchain", written(toolchain)?),
            ("toolchains", written(toolchains)?),
            ("ori", written(ori)?),
            ("cache", written(&folder.join("out/cache"))?),
            ("cores", std::thread::available_parallelism()?.to_string()),
        ];
        let reports = folder.join("launch");
        for folder in [&reports, &folder.join("tmp"), &folder.join("kept")] {
            files::empty(folder)?;
        }
        let launcher = Launcher { program: launcher.to_path_buf(), folder: reports };
        Ok(Bench { tables, names: names.into(), launcher, folder: folder.to_path_buf() })
    }

    /// The first line of what a compiler says about its version, without its name.
    pub(crate) fn version(&self, build: &Build) -> Result<String> {
        let mut command = self.compiler(build)?;
        command.args(self.arguments(build)?).arg("--version");
        let output = command.output().with_context(|| format!("cannot start {}", command.get_program().display()))?;
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        let version =
            text.lines().next().and_then(|line| line.split_once(' ')).map(|(_, version)| version.trim().to_string());
        let said = || format!("{} does not say its version: {}", build.id, String::from_utf8_lossy(&output.stderr));
        version.with_context(said)
    }

    /// The builds that show how a program has to behave.
    fn references(&self) -> impl Iterator<Item = &'a Build> + Clone {
        self.tables.builds.iter().filter(|build| build.against.is_none())
    }

    /// One of them, for whatever is the same with all of them.
    fn reference(&self) -> Result<&'a Build> {
        self.references().next().context("the tables name no build of rustc")
    }

    /// The builds that are made of a program.
    fn builds_for(&self, program: &Program) -> impl Iterator<Item = &'a Build> {
        self.tables.builds.iter().filter(|build| program.is_for(build))
    }

    /// The version of rustc.
    pub(crate) fn rustc(&self) -> Result<String> {
        self.version(self.reference()?)
    }

    /// What rustc has against a program that needs nothing beside it. Nothing, if it builds.
    pub(crate) fn errors(&self, text: &str, edition: &str) -> Result<Vec<String>> {
        files::empty(&self.folder.join("source"))?;
        self.write(text)?;
        let compiled = self.compile_anew(self.reference()?, edition, Look::Whole)?;
        Ok(if compiled.figures.is_some() { vec![] } else { compiled.said.reasons(compiled.end).all() })
    }

    /// Why nothing can be compared with a program: rustc builds and runs it as often as it would if it were measured.
    /// Nothing, if it does the same each time.
    pub fn unfit(&self, program: &Program) -> Result<Vec<String>> {
        self.place(program)?;
        let mut judge = Judge::new(program.is_failing);
        for build in (0..self.rounds(program)).flat_map(|_| self.references()) {
            if judge.without_reference().is_none() {
                let seen = self.try_out(program, build, &mut Taken::default())?;
                judge.see(build, Start::Clean, seen);
            }
        }
        Ok(judge.without_reference().unwrap_or_default())
    }

    /// The state of a program that no build of ori gives, with the reasons, if both are certain without rustc: ori only
    /// names what it lacks for the program, or it is known that nothing can be compared with it. If ori has anything else
    /// against a program, either of the two can be wrong.
    fn refusal(&self, program: &Program) -> Result<Option<(State, Vec<String>)>> {
        self.write(&program.text)?;
        let mut judge = Judge::new(program.is_failing);
        let starts_anew = |build: &&Build| build.compiler == CompilerId::Ori && build.stay.is_empty();
        for build in self.builds_for(program).filter(starts_anew) {
            let compiled = self.compile_anew(build, &program.edition, Look::Whole)?;
            if compiled.figures.is_some() {
                return Ok(None);
            }
            judge.see(build, Start::Clean, Seen::Refused(compiled.said.reasons(compiled.end)));
        }
        if !program.unfit.is_empty() {
            return Ok(Some((State::NoReference, program.unfit.clone())));
        }
        Ok(Some(judge.verdict()).filter(|(state, _)| *state == State::NotYet))
    }

    /// Finds out the state of a program, with as little work as that takes.
    pub fn check(&self, program: &Program) -> Result<(State, Vec<String>)> {
        self.place(program)?;
        if let Some(refusal) = self.refusal(program)? {
            return Ok(refusal);
        }
        let mut judge = Judge::new(program.is_failing);
        // The verdict needs only the references and the builds of ori.
        let counts = |build: &&Build| build.against.is_none() || build.compiler == CompilerId::Ori;
        for build in self.builds_for(program).filter(counts) {
            if !self.goes_on_with(build, &judge) {
                continue;
            }
            let taken = &mut Taken::default();
            if build.stay.is_empty() {
                let seen = self.try_out(program, build, taken)?;
                self.see(build, seen, &mut judge)?;
            } else {
                // Nobody asks what comes after a change here.
                self.build_again(program, build, &OnceCell::from(None), taken, &mut judge)?;
            }
        }
        Ok(judge.verdict())
    }

    /// How often a program is built and run with each build, unless that takes too long.
    fn rounds(&self, program: &Program) -> usize {
        let settings = &self.tables.settings;
        if program.task.is_some() { settings.rounds } else { settings.rounds_alone }
    }

    /// Builds and runs the program until there are enough samples of everything. Before that, ori shows whether it can do
    /// anything with it at all. If it cannot, all of rustc's figures would stand for themselves, so nothing is measured.
    /// `each` is given this first try and every round. It does it when it is time for it, and tells how long that took.
    pub fn measure(
        &self,
        program: &Program,
        mut each: impl FnMut(&mut dyn FnMut() -> Result<()>) -> Result<Duration>,
    ) -> Result<Measured> {
        self.place(program)?;
        let mut refusal = None;
        each(&mut || {
            refusal = self.refusal(program)?;
            Ok(())
        })?;
        if let Some((state, missing)) = refusal {
            let (samples, others) = (BTreeMap::new(), vec![]);
            return Ok(Measured { state, missing, rounds: 0, spent: Duration::ZERO, samples, others });
        }
        let wanted = self.rounds(program);
        let enough = Duration::from_secs(self.tables.settings.enough_seconds);
        let changed = OnceCell::new();
        let mut judge = Judge::new(program.is_failing);
        let mut taken: BTreeMap<BuildId, Taken> = BTreeMap::new();
        let mut spent = Duration::ZERO;
        let mut rounds = 0;
        while rounds < wanted && (rounds < 2 || spent < enough) && judge.without_reference().is_none() {
            spent += each(&mut || self.round(program, &changed, &mut taken, &mut judge))?;
            rounds += 1;
        }
        let (state, missing) = judge.verdict();
        let is_fit = |build: &&Build| state != State::NoReference && judge.goes_on_with(build);
        let samples = self.builds_for(program).filter(is_fit);
        let samples =
            samples.filter_map(|build| Some((build.id.clone(), taken.remove(&build.id)?.samples()))).collect();
        let others = judge.differences(CompilerId::Rustc);
        Ok(Measured { state, missing, rounds, spent, samples, others })
    }

    /// Everything once with each build, as far as there is any use in it.
    fn round(
        &self,
        program: &Program,
        changed: &OnceCell<Option<String>>,
        taken: &mut BTreeMap<BuildId, Taken>,
        judge: &mut Judge,
    ) -> Result<()> {
        for build in self.builds_for(program) {
            if !self.goes_on_with(build, judge) {
                continue;
            }
            let taken = taken.entry(build.id.clone()).or_default();
            if build.stay.is_empty() {
                let seen = self.try_out(program, build, taken)?;
                self.see(build, seen, judge)?;
            }
            if self.goes_on_with(build, judge) {
                self.build_again(program, build, changed, taken, judge)?;
            }
        }
        Ok(())
    }

    /// Whether there is any use in going on with a build. What a compiler cannot build when it starts anew, it cannot build
    /// when it stays either.
    fn goes_on_with(&self, build: &Build, judge: &Judge) -> bool {
        judge.without_reference().is_none()
            && [Some(build), self.tables.anew(build)].into_iter().flatten().all(|build| judge.goes_on_with(build))
    }

    /// Takes in what a build did. If its program did something else than rustc's, the latter runs once more, since one that
    /// shows the time, for example, does the same twice in a row and something else a little later.
    fn see(&self, build: &Build, seen: Seen, judge: &mut Judge) -> Result<()> {
        let has_run = matches!(seen, Seen::Behaved(_));
        judge.see(build, Start::Clean, seen);
        let mut others = self.tables.builds.iter().filter(|other| build.against.as_ref() == Some(&other.id));
        if has_run
            && judge.difference(&build.id).is_some()
            && let Some(reference) = others.next()
        {
            let (behaviour, _) = self.run(&self.kept(reference), Way::Trace, self.tables.settings.running)?;
            judge.see(reference, Start::Clean, Seen::Behaved(vec![behaviour]));
        }
        Ok(())
    }

    /// A clean build, and what its program does.
    fn try_out(&self, program: &Program, build: &Build, taken: &mut Taken) -> Result<Seen> {
        self.write(&program.text)?;
        let clean = self.compile_anew(build, &program.edition, Look::Whole)?;
        let Some(figures) = &clean.figures else {
            return Ok(Seen::Refused(clean.said.reasons(clean.end)));
        };
        taken.all(CLEAN, figures);
        if let Some(ms) = figures.get("clock") {
            taken.one(LINES_PER_SECOND, program.lines as f64 / (ms / 1e3));
        }
        taken.one(FILES, files::size(&self.folder.join("out"))? as f64);
        taken.program(std::fs::read(self.made())?);
        // It is moved and not copied. While a file is open for writing, even in a child that another thread is about to
        // start, the system does not run it.
        std::fs::rename(self.made(), self.kept(build))?;

        let mut behaviours = vec![];
        for way in [Way::Count(self.tables.events(RUN)), Way::Trace] {
            let is_traced = matches!(way, Way::Trace);
            let (behaviour, mut figures) = self.run(&self.kept(build), way, self.tables.settings.running)?;
            if !is_traced {
                // This one also covers what the launcher held before it became the program.
                figures.remove("memory");
            }
            taken.all(RUN, &figures);
            let is_endless = behaviour.end.is_none();
            behaviours.push(behaviour);
            if is_endless {
                break;
            }
        }
        Ok(Seen::Behaved(behaviours))
    }

    /// Everything that follows a clean build and the run of its program. A compiler that stays has its clean build here as
    /// well.
    fn build_again(
        &self,
        program: &Program,
        build: &Build,
        changed: &OnceCell<Option<String>>,
        taken: &mut Taken,
        judge: &mut Judge,
    ) -> Result<()> {
        // Looking for a change builds as well, so it comes before anything that depends on what the last build left.
        let changed = match changed.get() {
            Some(known) => known.as_deref(),
            None => {
                let found = self.changed(program, build)?;
                changed.get_or_init(|| found).as_deref()
            }
        };
        let series = if build.stay.is_empty() {
            if let Some(figures) = self.only_start(build)? {
                taken.all(START, &figures);
            }
            self.series(program, build, changed, taken, judge)
        } else {
            self.series_while_it_stays(program, build, changed, taken, judge)
        };
        match series {
            Err(Stop::Refused(start, reasons)) => judge.see(build, start, Seen::Refused(reasons)),
            Err(Stop::Failed(error)) => return Err(error),
            Ok(()) => {}
        }
        Ok(())
    }

    /// The builds that tell the time of each step, and those that find what an earlier one left behind.
    fn series(
        &self,
        program: &Program,
        build: &Build,
        changed: Option<&str>,
        taken: &mut Taken,
        judge: &mut Judge,
    ) -> Result<(), Stop> {
        let edition = &program.edition;
        self.write(&program.text)?;
        let inside = self.compile_anew(build, edition, Look::Inside)?.worked(Start::Clean)?;
        self.take_inside(CLEAN, &inside, taken);
        if !build.cache.is_empty() {
            files::empty(&self.folder.join("out"))?;
            self.compile(build, edition, &build.cache, Look::Whole)?.worked(Start::Clean)?;
            taken.one(CACHE, files::size(&self.folder.join("out/cache"))? as f64);
        }
        let (figures, _) = self.compile(build, edition, &build.cache, Look::Whole)?.worked(Start::Again)?;
        taken.all(AGAIN, &figures);
        let Some(changed) = changed else {
            return Ok(());
        };
        self.write(changed)?;
        let (figures, _) = self.compile(build, edition, &build.cache, Look::Whole)?.worked(Start::Again)?;
        taken.all(CHANGED, &figures);
        self.try_changed(build, taken, judge)?;
        // Going back to what it was changes the same function once more.
        self.write(&program.text)?;
        let inside = self.compile(build, edition, &build.cache, Look::Inside)?.worked(Start::Again)?;
        self.take_inside(CHANGED, &inside, taken);
        Ok(())
    }

    /// The same for a compiler that stays: it builds the program, the same once more, and then a change to it. The first
    /// program can be another one than that of a compiler that starts anew, for example with room for later changes.
    fn series_while_it_stays(
        &self,
        program: &Program,
        build: &Build,
        changed: Option<&str>,
        taken: &mut Taken,
        judge: &mut Judge,
    ) -> Result<(), Stop> {
        let builds = self.compile_while_it_stays(program, build, changed, Look::Whole)?;
        for (what, (figures, _)) in [AGAIN, CHANGED].into_iter().zip(&builds[1..]) {
            taken.all(what, figures);
        }
        let first = self.kept(build);
        let bytes = std::fs::read(&first)?;
        let has_run = taken.program.as_ref() == Some(&bytes);
        taken.program(bytes);
        if !has_run {
            let (behaviour, _) = self.run(&first, Way::Count(vec![]), self.tables.settings.running)?;
            self.see(build, Seen::Behaved(vec![behaviour]), judge)?;
        }
        if changed.is_some() {
            self.try_changed(build, taken, judge)?;
            let builds = self.compile_while_it_stays(program, build, changed, Look::Inside)?;
            if let Some(inside) = builds.last() {
                self.take_inside(CHANGED, inside, taken);
            }
        }
        Ok(())
    }

    /// Lets a compiler that stays build the program, the same once more, and then the change if there is one. Gives the
    /// figures of each build, with what the compiler said in it. A copy of the first program is kept.
    fn compile_while_it_stays(
        &self,
        program: &Program,
        build: &Build,
        changed: Option<&str>,
        look: Look,
    ) -> Result<Vec<(Figures, Said)>, Stop> {
        files::empty(&self.folder.join("out"))?;
        self.write(&program.text)?;
        let mut turns = vec![Turn { copy: Some(self.kept(build)), put: None }];
        if let Some(changed) = changed {
            let next = self.folder.join("next.rs");
            std::fs::write(&next, changed).context("cannot write the change")?;
            turns.push(Turn { copy: None, put: Some([next, self.source()]) });
        }
        let flags = [build.cache.as_slice(), &build.stay].concat();
        let way = Way::Stay { events: self.events(look), made: self.made(), turns };
        let ran = self.call(build, &self.command_line(build, &program.edition, &flags, look)?, way)?;
        let Some(Report { end, answers, .. }) = ran.report else {
            return Err(Stop::Refused(Start::Again, Said::default().reasons(None)));
        };
        let said = |from: usize, to: usize| Said::read(&String::from_utf8_lossy(&ran.err[from..to]));
        let mut builds = vec![];
        let mut heard = 0;
        for answer in answers {
            if !answer.is_built {
                let start = if builds.is_empty() { Start::Clean } else { Start::Again };
                return Err(Stop::Refused(start, said(heard, ran.err.len()).reasons(Some(end))));
            }
            let before = std::mem::replace(&mut heard, answer.messages as usize);
            builds.push((answer.figures, said(before, heard)));
        }
        if end != End::Exit(0) {
            return Err(Stop::Refused(Start::Again, said(heard, ran.err.len()).reasons(Some(end))));
        }
        Ok(builds)
    }

    /// Runs the program that was built after a change, unless the same one has run before or nothing can be compared with
    /// it.
    fn try_changed(&self, build: &Build, taken: &mut Taken, judge: &mut Judge) -> Result<()> {
        let bytes = Some(std::fs::read(self.made())?);
        let is_comparable =
            build.against.as_ref().is_none_or(|against| judge.reference(Start::Again, against).is_some());
        if is_comparable && taken.changed != bytes {
            let mut limits = self.tables.settings.running;
            if build.compiler == CompilerId::Rustc {
                // Another number can keep a program busy forever. There is no use in waiting for that to the end.
                limits.processor_seconds = limits.processor_seconds.min(taken.seconds().saturating_mul(10) + 1);
            }
            let (behaviour, _) = self.run(&self.made(), Way::Count(vec![]), limits)?;
            judge.see(build, Start::Again, Seen::Behaved(vec![behaviour]));
            taken.changed = bytes;
        }
        Ok(())
    }

    /// The program with a change to one of its functions. `None` if no change that is tried gives a valid program.
    fn changed(&self, program: &Program, build: &Build) -> Result<Option<String>> {
        // The parser does not know everything that old editions allow. What it cannot read goes without this figure.
        let changes = source::changes(&program.text).unwrap_or_default();
        for change in changes.into_iter().take(TRIES) {
            let text = source::apply(&program.text, vec![change]);
            self.write(&text)?;
            if self.compile_anew(build, &program.edition, Look::Whole)?.figures.is_some() {
                return Ok(Some(text));
            }
        }
        Ok(None)
    }

    /// Takes what was seen inside of a build: how many threads it had, and from what it has said of its passes the steps,
    /// with what went on beside them. That build was longer than usual, since for each pass a compiler also looks up how
    /// much memory it uses. So the whole time is that of the last build of this kind that only worked.
    fn take_inside(&self, what: &str, (figures, said): &(Figures, Said), taken: &mut Taken) {
        if let Some(threads) = figures.get(THREADS) {
            taken.one(&format!("{what}.{THREADS}"), *threads);
        }
        if let Some(whole) = taken.last(&format!("{what}.clock")) {
            taken.all(what, &said.steps(&self.tables.steps, whole));
            taken.all(&format!("{what}{BESIDE}"), &said.times(&self.tables.beside));
        }
    }

    /// Puts the source where it is built, with the modules that belong to it.
    fn place(&self, program: &Program) -> Result<()> {
        let folder = self.folder.join("source");
        files::empty(&folder)?;
        if let Some(shared) = &program.shared {
            files::copy(shared, &folder.join(shared.file_name().context("a folder has a name")?))?;
        }
        Ok(())
    }

    fn source(&self) -> PathBuf {
        self.folder.join("source/program.rs")
    }

    fn write(&self, text: &str) -> Result<()> {
        std::fs::write(self.source(), text).context("cannot write the program's source")
    }

    /// A compiler as it is called for every build, without anything of the person's own settings.
    fn compiler(&self, build: &Build) -> Result<Command> {
        let program = build.program.as_ref().unwrap_or(&self.tables.compiler(build)?.program);
        let mut command = Command::new(tables::fill(program, &self.names));
        command.env_clear().env("PATH", "/usr/bin").env("LC_ALL", "C").env("TMPDIR", self.folder.join("tmp"));
        // Both take flags that are not stable yet: to tell the time of each step, and to say how a program panics.
        command.env("RUSTC_BOOTSTRAP", "1").current_dir(&self.folder);
        Ok(command)
    }

    fn arguments(&self, build: &Build) -> Result<Vec<String>> {
        let arguments = &self.tables.compiler(build)?.arguments;
        Ok(arguments.iter().map(|argument| tables::fill(argument, &self.names)).collect())
    }

    /// What is counted in a build.
    fn events(&self, look: Look) -> Vec<String> {
        match look {
            Look::Whole => self.tables.events(CLEAN),
            Look::Inside => vec![THREADS.to_string()],
        }
    }

    /// Builds into an empty folder, with no cache.
    fn compile_anew(&self, build: &Build, edition: &str, look: Look) -> Result<Compiled> {
        files::empty(&self.folder.join("out"))?;
        self.compile(build, edition, &[], look)
    }

    /// Builds beside whatever the last build left.
    fn compile(&self, build: &Build, edition: &str, cache: &[String], look: Look) -> Result<Compiled> {
        let way = Way::Count(self.events(look));
        let ran = self.call(build, &self.command_line(build, edition, cache, look)?, way)?;
        let end = ran.report.as_ref().map(|report| report.end);
        let is_built = end == Some(End::Exit(0)) && self.made().is_file();
        let figures = ran.report.filter(|_| is_built).map(|Report { figures, .. }| figures);
        Ok(Compiled { figures, said: Said::read(&String::from_utf8_lossy(&ran.err)), end })
    }

    /// The records and the compiler need the same values for the names in the table.
    pub(crate) fn flags(&self, build: &Build, extra: &[String]) -> Result<Vec<String>> {
        let mut arguments = self.arguments(build)?;
        arguments.extend(build.flags.iter().chain(extra).map(|flag| tables::fill(flag, &self.names)));
        Ok(arguments)
    }

    /// What a compiler is given to build the program with these flags.
    fn command_line(&self, build: &Build, edition: &str, flags: &[String], look: Look) -> Result<Vec<String>> {
        let mut arguments = self.flags(build, flags)?;
        let always = ["--error-format=json", "--edition", edition, "-o"];
        arguments.extend(look.flags().iter().chain(&always).map(|text| text.to_string()));
        arguments.extend([written(&self.made())?, written(&self.source())?]);
        Ok(arguments)
    }

    /// Starts the compiler and lets it do nothing but say its version. `None` if it cannot do that.
    fn only_start(&self, build: &Build) -> Result<Option<Figures>> {
        let mut arguments = self.arguments(build)?;
        arguments.push("--version".to_string());
        let report = self.call(build, &arguments, Way::Count(self.tables.events(START)))?.report;
        Ok(report.filter(|report| report.end == End::Exit(0)).map(|report| report.figures))
    }

    /// Calls a compiler and measures it in this way.
    fn call(&self, build: &Build, arguments: &[String], way: Way) -> Result<Ran> {
        let compiler = self.compiler(build)?;
        let program = PathBuf::from(compiler.get_program());
        let mut around = held_to_limits(&self.launcher.program);
        around
            .env_clear()
            .envs(compiler.get_envs().filter_map(|(name, value)| Some((name, value?))))
            .current_dir(&self.folder);
        let order = Order { limits: self.tables.settings.compiling, way };
        let ran = self.launcher.run(around, &program, arguments, &order)?;
        let is_started = ran.report.as_ref().is_none_or(|report| report.end != End::NotStarted);
        let words = String::from_utf8_lossy(&ran.err);
        ensure!(is_started, "cannot start {}: {}", program.display(), words.trim());
        Ok(ran)
    }

    /// Where every compiler puts its program.
    fn made(&self) -> PathBuf {
        self.folder.join("out/program")
    }

    /// Where the program of a build lies while the next ones are made.
    fn kept(&self, build: &Build) -> PathBuf {
        self.folder.join("kept").join(build.id.as_str())
    }

    /// Runs a program in the sandbox. There is no other way to start one.
    fn run(&self, program: &Path, way: Way, limits: Limits) -> Result<(Behaviour, Figures)> {
        let order = Order { limits, way };
        let around = sandbox::around(program, &self.launcher.program, &order.limits);
        let ran = self.launcher.run(around, Path::new(sandbox::PROGRAM), &[], &order)?;
        let end = ran.report.as_ref().map(|report| report.end);
        let figures = ran.report.map(|report| report.figures).unwrap_or_default();
        Ok((Behaviour { end, out: ran.out, err: ran.err }, figures))
    }
}

fn written(path: &Path) -> Result<String> {
    path.to_str().map(str::to_string).with_context(|| format!("{} cannot be written down", path.display()))
}
