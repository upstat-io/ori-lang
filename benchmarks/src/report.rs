//! Says how many times faster ori is than rustc, for every program and for all of them together.

use std::collections::BTreeMap;

use crate::records::{Better, Build, BuildId, CompilerId, Metric, MetricId, Origin, ProgramId, Record, State, middle};

/// What is compared, with its name in the report. The first two are what ori's targets are about.
const CASES: &[(&str, &str)] =
    &[("clean build", "compile.clean.clock"), ("after a change", "compile.changed.clock"), ("running it", "run.clock")];

/// The factors of one program: for every case, one for each of its columns.
type Factors = Vec<Option<f64>>;

/// A build of ori, and one of rustc beside it.
#[derive(Clone, Copy)]
struct Pair<'a> {
    ori: &'a Build,
    rustc: &'a Build,
    /// What it is called above its columns.
    letter: char,
}

/// Something that is compared, with a column for each pair that any program has a factor for.
struct Case<'a> {
    name: &'static str,
    metric: MetricId,
    pairs: Vec<Pair<'a>>,
}

impl Case<'_> {
    /// Its columns lie side by side, and its name needs some room above them.
    fn width(&self) -> usize {
        (self.pairs.len() * 9).max(self.name.len())
    }
}

/// A table with a line for each program that both compilers build, the middle of all lines, and the large program.
pub fn report(records: &[Record]) -> String {
    let known = Known::read(records);
    let pairs = known.pairs();
    let cases = known.cases(&pairs);
    let mut text = heading(&pairs, &cases);
    let mut all = vec![];
    for (program, lines) in &known.programs {
        let factors = known.factors(program, &cases);
        if factors.iter().any(Option::is_some) {
            text.push_str(&line(program.as_str(), &factors, &cases));
            // The large program stands for itself, as one line of many it would hardly count.
            if lines.is_none() {
                all.push(factors);
            }
        }
    }
    let in_column = |column: usize| all.iter().filter_map(|factors| factors[column]).collect::<Vec<_>>();
    let columns = cases.iter().map(|case| case.pairs.len()).sum();
    let middles = (0..columns).map(|column| middle(&mut in_column(column))).collect();
    text.push('\n');
    text.push_str(&line(&format!("the middle of {} programs", all.len()), &middles, &cases));
    for (program, lines) in &known.programs {
        if let Some(lines) = lines {
            let factors = known.factors(program, &cases);
            text.push_str(&line(&format!("the large program, {lines} lines"), &factors, &cases));
        }
    }
    text + &known.states()
}

/// What the records say, by what is asked for.
struct Known<'a> {
    /// With the number of lines of those that solve no task.
    programs: BTreeMap<&'a ProgramId, Option<u64>>,
    states: BTreeMap<(&'static str, State), usize>,
    builds: Vec<&'a Build>,
    metrics: BTreeMap<&'a MetricId, &'a Metric>,
    values: BTreeMap<(&'a ProgramId, &'a BuildId, &'a MetricId), f64>,
}

impl<'a> Known<'a> {
    fn read(records: &'a [Record]) -> Known<'a> {
        let (programs, states, builds) = (BTreeMap::new(), BTreeMap::new(), vec![]);
        let mut known = Known { programs, states, builds, metrics: BTreeMap::new(), values: BTreeMap::new() };
        for record in records {
            match record {
                Record::Program(program) => {
                    known.programs.insert(&program.id, program.task.is_none().then_some(program.lines));
                    let origin = if program.origin == Origin::Own { "own" } else { "published" };
                    *known.states.entry((origin, program.state)).or_default() += 1;
                }
                Record::Build(build) => known.builds.push(build),
                Record::Metric(metric) => {
                    known.metrics.insert(&metric.id, metric);
                }
                Record::Result(result) => {
                    known.values.insert((&result.program, &result.build, &result.metric), result.value.value);
                }
                Record::Source(_) | Record::Task(_) | Record::Run(_) => {}
            }
        }
        known
    }

    /// Each build of ori with the one of rustc that it is compared with. The first with a profile stands beside all others of
    /// rustc's with that profile as well.
    fn pairs(&self) -> Vec<Pair<'a>> {
        let of = |compiler| self.builds.iter().copied().filter(move |build: &&Build| build.compiler == compiler);
        let partners = |ori: &'a Build| {
            let is_other = move |rustc: &&Build| ori.against.as_ref() != Some(&rustc.id);
            let is_first =
                of(CompilerId::Ori).find(|other| other.profile == ori.profile).is_some_and(|other| other.id == ori.id);
            let of_profile = of(CompilerId::Rustc).filter(|rustc| rustc.profile == ori.profile);
            let mut partners: Vec<_> = of_profile.filter(|rustc| is_first || !is_other(rustc)).collect();
            partners.sort_by_key(is_other);
            partners.into_iter().map(move |rustc| (ori, rustc))
        };
        let pairs = of(CompilerId::Ori).flat_map(partners);
        pairs.zip('A'..='Z').map(|((ori, rustc), letter)| Pair { ori, rustc, letter }).collect()
    }

    fn cases(&self, pairs: &[Pair<'a>]) -> Vec<Case<'a>> {
        let case = |(name, metric): &(&'static str, &str)| {
            let metric = MetricId::from(*metric);
            let has_any =
                |pair: &&Pair| self.programs.keys().any(|program| self.factor(program, &metric, pair).is_some());
            let pairs = pairs.iter().filter(has_any).copied().collect();
            Case { name, metric, pairs }
        };
        CASES.iter().map(case).filter(|case| !case.pairs.is_empty()).collect()
    }

    fn factors(&self, program: &ProgramId, cases: &[Case]) -> Factors {
        let of_case = |case: &Case| -> Factors {
            case.pairs.iter().map(|pair| self.factor(program, &case.metric, pair)).collect()
        };
        cases.iter().flat_map(of_case).collect()
    }

    /// How many times better one build is than the other. `None` if one of the two figures is missing, or the program does not
    /// count.
    fn factor(&self, program: &ProgramId, metric: &MetricId, pair: &Pair) -> Option<f64> {
        let value = |build: &Build| self.values.get(&(program, &build.id, metric)).copied();
        let described = self.metrics.get(metric)?;
        let ours =
            self.builds.iter().filter(|build| build.compiler == CompilerId::Ori).filter_map(|build| value(build));
        if !described.counts(ours) {
            return None;
        }
        better_by(described.better, value(pair.rustc)?, value(pair.ori)?)
    }

    fn states(&self) -> String {
        let line = |((origin, state), count): (&(&str, State), &usize)| format!("{count:>5} {origin} {state}\n");
        format!("\n{}", self.states.iter().map(line).collect::<String>())
    }
}

/// How many times better the figure of ori is than the one of rustc. `None` if one of them is nothing.
fn better_by(better: Better, rustc: f64, ori: f64) -> Option<f64> {
    let factor = match better {
        Better::Lower => rustc / ori,
        Better::Higher => ori / rustc,
    };
    (rustc > 0.0 && ori > 0.0).then_some(factor)
}

/// Which letter stands for which pair, with what has to be known about it, and the names of the columns.
fn heading(pairs: &[Pair], cases: &[Case]) -> String {
    let about = |Pair { ori, rustc, letter }: &Pair| {
        // What is said about a build of ori holds for the comparison with its own partner.
        let is_partner = ori.against.as_ref() == Some(&rustc.id);
        let note = if is_partner { &ori.note } else { &rustc.note };
        let note = note.as_ref().map_or(String::new(), |note| format!("      {note}\n"));
        format!("  {letter}  {} against {}\n{note}", ori.id, rustc.id)
    };
    let about: String = pairs.iter().map(about).collect();
    let names: String = cases.iter().map(|case| format!("{:^width$} ", case.name, width = case.width())).collect();
    let letters = cases.iter().flat_map(|case| &case.pairs).map(|pair| pair.letter.to_string());
    let columns = columns(letters, cases);
    format!("How many times faster ori is than rustc\n\n{about}\n{:60}{}\n{:60}{columns}\n", "", names.trim_end(), "")
}

fn line(name: &str, factors: &Factors, cases: &[Case]) -> String {
    let shown = factors.iter().map(|factor| factor.map_or("-".to_string(), |factor| format!("{factor:.2}")));
    let name: String = name.chars().take(59).collect();
    format!("{name:<60}{}\n", columns(shown, cases))
}

/// Puts one text into each column, with a gap behind those of each case.
fn columns(mut texts: impl Iterator<Item = String>, cases: &[Case]) -> String {
    let of_case = |case: &Case| {
        let texts: String = texts.by_ref().take(case.pairs.len()).map(|text| format!(" {text:>8}")).collect();
        format!("{texts:>width$} ", width = case.width())
    };
    cases.iter().map(of_case).collect::<String>().trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;
    use crate::records::{Group, Metric, Outcome, Profile, Program, Value};

    fn program(id: &str, task: Option<&str>, state: State) -> Record {
        let (task, file) = (task.map(Into::into), id.to_string());
        let (origin, url, missing) = (Origin::Own, None, vec![]);
        Record::Program(Program { id: id.into(), task, origin, file, url, lines: 1234, state, missing })
    }

    fn build(id: &str, profile: Profile, against: Option<&str>) -> Record {
        let compiler = if id.starts_with("ori") { CompilerId::Ori } else { CompilerId::Rustc };
        let (against, note) = (against.map(BuildId::from), against.map(|_| format!("{id} is young.")));
        Record::Build(Build { id: id.into(), compiler, profile, version: "1".into(), flags: vec![], against, note })
    }

    fn metric(id: &str, better: Better) -> Record {
        let (title, unit, how) = (String::new(), "ms".into(), String::new());
        let (group, exact, counts_from) = (Group::Compiling, false, None);
        Record::Metric(Metric { id: id.into(), title, group, unit, better, exact, how, counts_from })
    }

    /// The numbers in the line that begins with a name.
    fn line(report: &str, name: &str) -> Vec<String> {
        let line = report.lines().find(|line| line.starts_with(name)).unwrap_or_else(|| panic!("{name}: {report}"));
        line[60..].split_whitespace().map(str::to_string).collect()
    }

    /// The figures of one program, for both builds of rustc and both of ori.
    fn results(program: &str, metric: &str, values: [f64; 4]) -> Vec<Record> {
        let builds = ["rustc-debug", "rustc-release", "ori-debug", "ori-release"];
        let result = |(build, value): (&str, f64)| {
            let value = Value { value, low: value, high: value, samples: 3 };
            Record::Result(Outcome {
                program: program.into(),
                build: build.into(),
                metric: metric.into(),
                run: "x".into(),
                value,
            })
        };
        builds.into_iter().zip(values).map(result).collect()
    }

    #[test]
    fn factors_and_middles_come_out_as_everywhere_else() {
        #[derive(Deserialize)]
        struct Cases {
            factors: Vec<Factor>,
            middles: Vec<Middle>,
            counting: Vec<Counting>,
        }
        #[derive(Deserialize)]
        struct Factor {
            better: Better,
            rustc: f64,
            ori: f64,
            factor: Option<f64>,
        }
        #[derive(Deserialize)]
        struct Middle {
            of: Vec<f64>,
            middle: f64,
        }
        #[derive(Deserialize)]
        struct Counting {
            from: Option<f64>,
            ori: Vec<f64>,
            counts: bool,
        }
        let Cases { factors, middles, counting } = toml::from_str(include_str!("../tests/compared.toml")).unwrap();
        for Factor { better, rustc, ori, factor } in &factors {
            assert_eq!(better_by(*better, *rustc, *ori), *factor, "{better:?}: {rustc} and {ori}");
        }
        middles.into_iter().for_each(|mut case| assert_eq!(middle(&mut case.of), Some(case.middle)));
        for Counting { from, ori, counts } in counting {
            let Record::Metric(described) = metric("run.clock", Better::Lower) else { unreachable!() };
            let described = Metric { counts_from: from, ..described };
            assert_eq!(described.counts(ori.iter().copied()), counts, "{ori:?} from {from:?} on");
        }
    }

    #[test]
    fn factors_say_how_many_times_faster_ori_is() {
        let mut records = vec![
            build("rustc-debug", Profile::Debug, None),
            build("rustc-release", Profile::Release, None),
            build("ori-debug", Profile::Debug, Some("rustc-debug")),
            build("ori-release", Profile::Release, Some("rustc-release")),
            metric("compile.clean.clock", Better::Lower),
            metric("compile.changed.clock", Better::Lower),
            program("a", Some("A"), State::Possible),
            program("b", Some("B"), State::Possible),
            program("c", Some("C"), State::NotYet),
            program("own/large", None, State::Possible),
        ];
        records.extend(results("a", "compile.clean.clock", [100.0, 300.0, 50.0, 60.0]));
        records.extend(results("b", "compile.clean.clock", [100.0, 300.0, 200.0, 30.0]));
        records.extend(results("own/large", "compile.clean.clock", [9000.0, 9000.0, 10.0, 90.0]));
        // Nothing can be divided by nothing, and a figure without its counterpart says nothing.
        records.extend(results("a", "compile.changed.clock", [100.0, 300.0, 0.0, 60.0]));
        records.extend(results("c", "compile.clean.clock", [100.0, 300.0, 1.0, 1.0]).into_iter().take(2));
        let report = report(&records);
        assert_eq!(line(&report, "a "), ["2.00", "5.00", "5.00"]);
        assert_eq!(line(&report, "b "), ["0.50", "10.00", "-"]);
        assert_eq!(line(&report, "the middle of 2 programs"), ["1.25", "7.50", "5.00"]);
        assert_eq!(line(&report, "the large program, 1234 lines"), ["900.00", "100.00", "-"]);
        // What nobody has measured has no column, and each of the others stands below its case and its letter.
        assert!(!report.contains("running it"), "{report}");
        let (name, letters) =
            report.lines().zip(report.lines().skip(1)).find(|(line, _)| line.contains("clean build")).unwrap();
        assert_eq!(letters.split_whitespace().collect::<Vec<_>>(), ["A", "B", "B"]);
        assert!(name.find("after a change").unwrap() > letters.find('B').unwrap(), "{report}");
        assert_eq!(letters.len(), report.lines().find(|line| line.starts_with("a ")).unwrap().len());
        assert!(!report.lines().any(|line| line.starts_with("c ")));
        assert!(report.contains("    3 own possible\n") && report.contains("    1 own not yet\n"));
    }

    #[test]
    fn the_middle_is_rounded_only_when_it_is_shown() {
        let mut records = vec![
            build("rustc-debug", Profile::Debug, None),
            build("ori-debug", Profile::Debug, Some("rustc-debug")),
            metric("run.clock", Better::Lower),
            program("a", Some("A"), State::Possible),
            program("b", Some("B"), State::Possible),
        ];
        // The middle is 1.0353. Cut to three digits first, both would be 1.035, which is shown as 1.03.
        records.extend(results("a", "run.clock", [103.52, 1.0, 100.0, 1.0]));
        records.extend(results("b", "run.clock", [103.54, 1.0, 100.0, 1.0]));
        assert_eq!(line(&report(&records), "the middle of 2 programs"), ["1.04"]);
    }

    #[test]
    fn a_program_that_is_over_too_soon_does_not_count() {
        let Record::Metric(described) = metric("run.clock", Better::Lower) else { unreachable!() };
        let mut records = vec![
            build("rustc-debug", Profile::Debug, None),
            build("rustc-release", Profile::Release, None),
            build("ori-debug", Profile::Debug, Some("rustc-debug")),
            build("ori-release", Profile::Release, Some("rustc-release")),
            Record::Metric(Metric { counts_from: Some(1.0), ..described }),
            program("long", Some("A"), State::Possible),
            program("short", Some("B"), State::Possible),
            program("half", Some("C"), State::Possible),
        ];
        records.extend(results("long", "run.clock", [8.0, 1.0, 4.0, 4.0]));
        records.extend(results("short", "run.clock", [0.7, 0.7, 0.7, 0.7]));
        // It would count for one build of ori and not for the other, so the two would go by different programs.
        records.extend(results("half", "run.clock", [9.0, 0.7, 1.0, 0.9]));
        let report = report(&records);
        assert_eq!(line(&report, "the middle of 1 programs"), ["2.00", "0.25"]);
        assert!(!report.lines().any(|line| line.starts_with("short") || line.starts_with("half")), "{report}");
    }

    #[test]
    fn a_build_is_compared_with_the_one_it_names_and_shown_beside_the_others() {
        // A second build of ori with that profile stands only beside the one that it names.
        let two = ["ori-debug", "ori-second"].map(|id| build(id, Profile::Debug, Some("rustc-debug")));
        let others = ["rustc-debug", "rustc-plain"].map(|id| build(id, Profile::Debug, None));
        let records: Vec<Record> = others.into_iter().chain(two).collect();
        let pairs = Known::read(&records).pairs();
        let named: Vec<_> =
            pairs.iter().map(|pair| (pair.letter, pair.ori.id.as_str(), pair.rustc.id.as_str())).collect();
        assert_eq!(
            named,
            [('A', "ori-debug", "rustc-debug"), ('B', "ori-debug", "rustc-plain"), ('C', "ori-second", "rustc-debug")]
        );

        let report = |against: Option<&str>| {
            let mut records = vec![
                build("rustc-debug", Profile::Debug, None),
                build("rustc-release", Profile::Release, None),
                build("rustc-plain", Profile::Debug, None),
                build("ori-debug", Profile::Debug, against),
                metric("run.clock", Better::Lower),
                program("a", Some("A"), State::Possible),
            ];
            records.extend(results("a", "run.clock", [300.0, 1.0, 50.0, 1.0]));
            let mut plain = results("a", "run.clock", [100.0; 4]).remove(0);
            let Record::Result(outcome) = &mut plain else { unreachable!() };
            outcome.build = "rustc-plain".into();
            records.push(plain);
            super::report(&records)
        };
        let named = report(Some("rustc-plain"));
        assert_eq!(line(&named, "a "), ["2.00", "6.00"]);
        let about =
            "\n  A  ori-debug against rustc-plain\n      ori-debug is young.\n  B  ori-debug against rustc-debug\n";
        assert!(named.contains(about), "{named}");
        // Every column has its letter above it.
        let columns: Vec<_> = named.lines().filter(|line| line.trim_start().starts_with("A        B")).collect();
        assert_eq!(columns.len(), 1, "{named}");
        assert_eq!(columns[0].len(), named.lines().find(|line| line.starts_with("a ")).unwrap().len());
        // Without a name, they come as they stand in the file.
        assert_eq!(line(&report(None), "a "), ["6.00", "2.00"]);
    }
}
