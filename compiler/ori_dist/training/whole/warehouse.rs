//! A warehouse: orders are read from text, checked, booked and reported. It has modules, errors with causes, and objects
//! behind traits.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display};

use goods::{Kind, Money, Part, Shelf};
use orders::{Change, Order, Orders};
use reports::{Audience, Report, Summary, Table};

mod goods {
    use std::fmt;
    use std::ops::{AddAssign, Mul};

    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct Money {
        cents: i64,
    }

    impl Money {
        pub const fn new(whole: i64, cents: i64) -> Self {
            Money { cents: whole * 100 + cents }
        }

        pub fn less(self, percent: u8) -> Self {
            Money { cents: self.cents * (100 - i64::from(percent.min(100))) / 100 }
        }
    }

    impl Mul<u32> for Money {
        type Output = Self;

        fn mul(self, count: u32) -> Self {
            Money { cents: self.cents * i64::from(count) }
        }
    }

    impl AddAssign for Money {
        fn add_assign(&mut self, other: Self) {
            self.cents += other.cents;
        }
    }

    impl std::iter::Sum for Money {
        fn sum<I: Iterator<Item = Self>>(all: I) -> Self {
            all.fold(Money::default(), |mut sum, one| {
                sum += one;
                sum
            })
        }
    }

    impl fmt::Display for Money {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.pad(&format!("{}.{:02}", self.cents / 100, self.cents % 100))
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum Kind {
        Screw,
        Plate,
        Motor,
    }

    impl Kind {
        pub const ALL: [Kind; 3] = [Kind::Screw, Kind::Plate, Kind::Motor];

        pub(super) const fn letter(self) -> char {
            match self {
                Kind::Screw => 's',
                Kind::Plate => 'p',
                Kind::Motor => 'm',
            }
        }
    }

    impl TryFrom<char> for Kind {
        type Error = char;

        fn try_from(letter: char) -> Result<Self, Self::Error> {
            Kind::ALL.into_iter().find(|kind| kind.letter() == letter).ok_or(letter)
        }
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Part {
        pub kind: Kind,
        pub name: String,
        pub price: Money,
        pub(super) count: u32,
    }

    #[derive(Debug, Default)]
    pub struct Shelf {
        parts: Vec<Part>,
    }

    impl Shelf {
        #[must_use]
        pub fn with(mut self, kind: Kind, name: &str, price: Money, count: u32) -> Self {
            self.parts.push(Part { kind, name: name.into(), price, count });
            self
        }

        pub fn find(&mut self, kind: Kind, name: &str) -> Option<&mut Part> {
            self.parts.iter_mut().find(|part| part.kind == kind && part.name.eq_ignore_ascii_case(name))
        }

        pub fn parts(&self) -> std::slice::Iter<'_, Part> {
            self.parts.iter()
        }
    }
}

mod orders {
    use super::goods::Kind;
    use super::{Error, fmt};

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Order {
        pub who: String,
        pub kind: Kind,
        pub name: String,
        pub change: Change,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Change {
        Out(u32),
        In(u32),
        Gone,
    }

    #[derive(Debug)]
    pub enum Mistake {
        Missing(&'static str),
        Kind(char),
        Count { text: String, cause: std::num::ParseIntError },
    }

    impl fmt::Display for Mistake {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Mistake::Missing(what) => write!(f, "the {what} is missing"),
                Mistake::Kind(letter) => write!(f, "there is no kind {letter:?}"),
                Mistake::Count { text, .. } => write!(f, "{text:?} is no count"),
            }
        }
    }

    impl Error for Mistake {
        fn source(&self) -> Option<&(dyn Error + 'static)> {
            match self {
                Mistake::Count { cause, .. } => Some(cause),
                Mistake::Missing(_) | Mistake::Kind(_) => None,
            }
        }
    }

    impl From<char> for Mistake {
        fn from(letter: char) -> Self {
            Mistake::Kind(letter)
        }
    }

    /// The orders in a text, one per line.
    pub struct Orders<'t> {
        lines: std::iter::Enumerate<std::str::Lines<'t>>,
    }

    impl<'t> Orders<'t> {
        pub fn new(text: &'t str) -> Self {
            Orders { lines: text.lines().enumerate() }
        }

        fn order(line: &str) -> Result<Order, Mistake> {
            let mut words = line.split_ascii_whitespace();
            let mut next = |what| words.next().ok_or(Mistake::Missing(what));
            let who = next("name of who orders")?.trim_end_matches(':').to_string();
            let kind =
                next("kind")?.chars().next().map_or(Err(Mistake::Missing("kind")), |c| Ok(Kind::try_from(c)?))?;
            let name = next("name of the part")?.to_lowercase();
            let count =
                |text: &str| text.parse::<u32>().map_err(|cause| Mistake::Count { text: text.to_string(), cause });
            let change = match next("change")? {
                "gone" => Change::Gone,
                change => match change.split_at(1) {
                    ("+", more) => Change::In(count(more)?),
                    ("-", fewer) => Change::Out(count(fewer)?),
                    _ => Change::Out(count(change)?),
                },
            };
            Ok(Order { who, kind, name, change })
        }
    }

    impl Iterator for Orders<'_> {
        type Item = (usize, Result<Order, Mistake>);

        fn next(&mut self) -> Option<Self::Item> {
            let (at, line) = self.lines.by_ref().find(|(_, line)| !line.trim().is_empty())?;
            Some((at + 1, Self::order(line)))
        }
    }
}

mod reports {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Audience {
        Everyone,
        Owner,
    }

    pub trait Report {
        fn title(&self) -> std::borrow::Cow<'static, str>;

        fn lines(&self, shelf: &Shelf) -> Vec<String>;

        fn audience(&self) -> Audience {
            Audience::Everyone
        }

        fn print(&self, shelf: &Shelf) {
            let title = self.title();
            println!("{title}\n{}", "=".repeat(title.chars().count()));
            self.lines(shelf).iter().for_each(|line| println!("{line}"));
        }
    }

    pub struct Table {
        pub discount: Option<u8>,
    }

    impl Report for Table {
        fn title(&self) -> std::borrow::Cow<'static, str> {
            match self.discount {
                Some(percent) => format!("Parts, {percent} % off").into(),
                None => "Parts".into(),
            }
        }

        fn lines(&self, shelf: &Shelf) -> Vec<String> {
            let mut parts: Vec<&Part> = shelf.parts().collect();
            parts.sort_by(|one, other| other.price.cmp(&one.price).then_with(|| one.name.cmp(&other.name)));
            let price = |part: &Part| self.discount.map_or(part.price, |percent| part.price.less(percent));
            parts.iter().map(|part| format!("{:<10}|{:>8}|{:>4}", part.name, price(part), part.count)).collect()
        }
    }

    pub struct Summary<F: Fn(&Part) -> bool>(pub F);

    impl<F: Fn(&Part) -> bool> Report for Summary<F> {
        fn title(&self) -> std::borrow::Cow<'static, str> {
            "What it is worth".into()
        }

        fn lines(&self, shelf: &Shelf) -> Vec<String> {
            let mut by_kind: BTreeMap<Kind, (u32, Money)> = BTreeMap::new();
            for part in shelf.parts().filter(|part| self.0(part)) {
                let (count, worth) = by_kind.entry(part.kind).or_default();
                *count += part.count;
                *worth += part.price * part.count;
            }
            let all: Money = by_kind.values().map(|&(_, worth)| worth).sum();
            let kinds = by_kind.iter().map(|(kind, (count, worth))| format!("{kind:?}: {count} for {worth}"));
            kinds.chain(std::iter::once(format!("all: {all}"))).collect()
        }

        fn audience(&self) -> Audience {
            Audience::Owner
        }
    }
}

#[derive(Debug)]
enum Refusal<'o> {
    Unknown(&'o Order),
    TooFew { order: &'o Order, wanted: u32, there: u32 },
}

impl Display for Refusal<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Refusal::Unknown(Order { who, name, .. }) => write!(f, "{who} wants {name}, which we do not have"),
            Refusal::TooFew { order: Order { who, name, .. }, wanted, there } => {
                write!(f, "{who} wants {wanted} of {name}, and there are {there}")
            }
        }
    }
}

fn book<'o>(shelf: &mut Shelf, order: &'o Order) -> Result<u32, Refusal<'o>> {
    let part = shelf.find(order.kind, &order.name).ok_or(Refusal::Unknown(order))?;
    let there = part.count;
    part.count = match order.change {
        Change::In(more) => there.saturating_add(more),
        Change::Out(wanted) => there.checked_sub(wanted).ok_or(Refusal::TooFew { order, wanted, there })?,
        Change::Gone => 0,
    };
    Ok(part.count)
}

fn with_causes(error: &dyn Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        text += &format!(", because {error}");
        cause = error.source();
    }
    text
}

const ORDERS: &str = "
    anna: s m4 -200
    ben: plate steel +5
    anna: m small gone
    carl: s m8 1000

    dora: x what 1
    emil: s m4 some
    finn: s
    gina: p copper 1
";

pub fn main() {
    let mut shelf = Shelf::default()
        .with(Kind::Screw, "M4", Money::new(0, 5), 900)
        .with(Kind::Screw, "M8", Money::new(0, 12), 150)
        .with(Kind::Plate, "Steel", Money::new(14, 50), 12)
        .with(Kind::Motor, "Small", Money::new(89, 99), 3);
    let mut buyers = BTreeSet::new();
    for (line, order) in Orders::new(ORDERS) {
        let order = match order {
            Ok(order) => order,
            Err(mistake) => {
                println!("line {line}: {}", with_causes(&mistake));
                continue;
            }
        };
        match book(&mut shelf, &order) {
            Ok(left) => println!("line {line}: {left} left of {}", order.name),
            Err(refusal) => println!("line {line}: {refusal}"),
        }
        buyers.insert(order.who);
    }
    println!("ordered by {}", buyers.into_iter().collect::<Vec<_>>().join(", "));

    let reports: [Box<dyn Report>; 3] = [
        Box::new(Table { discount: None }),
        Box::new(Table { discount: Some(10) }),
        Box::new(Summary(|part: &Part| part.kind != Kind::Motor)),
    ];
    for audience in [Audience::Everyone, Audience::Owner] {
        reports.iter().filter(|report| report.audience() == audience).for_each(|report| report.print(&shelf));
    }
}
