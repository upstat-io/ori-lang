//! A lift in a house, driven by events that each say when the next one comes. What takes part in it is shared, and knows
//! what it belongs to.

use std::cell::{Cell, RefCell};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};
use std::fmt;
use std::rc::{Rc, Weak};

type Floor = i8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
struct Time(u32);

impl std::ops::Add<u32> for Time {
    type Output = Time;

    fn add(self, more: u32) -> Time {
        Time(self.0 + more)
    }
}

impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

/// What happens at some time. Of two things at the same time, the one that was planned first happens first.
struct Planned {
    at: Reverse<(Time, usize)>,
    what: Box<dyn FnOnce(&mut World)>,
}

impl PartialEq for Planned {
    fn eq(&self, other: &Self) -> bool {
        self.at == other.at
    }
}

impl Eq for Planned {}

impl PartialOrd for Planned {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Planned {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.at.cmp(&other.at)
    }
}

#[derive(Default)]
struct World {
    now: Time,
    planned: BinaryHeap<Planned>,
    count: usize,
    log: Vec<String>,
}

impl World {
    fn after(&mut self, seconds: u32, what: impl FnOnce(&mut World) + 'static) {
        self.count += 1;
        self.planned.push(Planned { at: Reverse((self.now + seconds, self.count)), what: Box::new(what) });
    }

    fn say(&mut self, what: impl fmt::Display) {
        self.log.push(format!("{} {what}", self.now));
    }

    /// Lets everything happen, and gives how many events there were.
    fn run(&mut self) -> usize {
        std::iter::from_fn(|| {
            let Planned { at: Reverse((now, _)), what } = self.planned.pop()?;
            self.now = now;
            what(self);
            Some(())
        })
        .count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Waiting,
    Moving { to: Floor },
    Open { since: Time },
}

struct House {
    name: String,
    floors: std::ops::RangeInclusive<Floor>,
    lifts: RefCell<Vec<Rc<Lift>>>,
}

struct Lift {
    number: usize,
    house: Weak<House>,
    state: Cell<State>,
    floor: Cell<Floor>,
    inside: RefCell<Vec<Rc<Person>>>,
    calls: RefCell<VecDeque<Rc<Person>>>,
}

#[derive(Debug)]
struct Person {
    name: &'static str,
    from: Floor,
    to: Floor,
}

impl House {
    fn new(name: &str, floors: std::ops::RangeInclusive<Floor>, lifts: usize) -> Rc<House> {
        let house = Rc::new(House { name: name.to_uppercase(), floors, lifts: RefCell::default() });
        let lift = |number| {
            Rc::new(Lift {
                number,
                house: Rc::downgrade(&house),
                state: Cell::new(State::Waiting),
                floor: Cell::new(*house.floors.start()),
                inside: RefCell::default(),
                calls: RefCell::default(),
            })
        };
        house.lifts.borrow_mut().extend((1..=lifts).map(lift));
        house
    }

    fn call(&self, world: &mut World, person: Person) {
        let person = Rc::new(person);
        if ![person.from, person.to].iter().all(|floor| self.floors.contains(floor)) {
            return world.say(format_args!("{} asks for a floor that {} does not have", person.name, self.name));
        }
        let lifts = self.lifts.borrow();
        let effort = |lift: &&Rc<Lift>| {
            let way = lift.floor.get().abs_diff(person.from);
            let busy = match lift.state.get() {
                State::Waiting => 0,
                State::Open { .. } => 2,
                State::Moving { to } if to == person.from => 1,
                State::Moving { .. } => 5,
            };
            (u32::from(way) + busy + 3 * lift.calls.borrow().len() as u32, lift.number)
        };
        let Some(lift) = lifts.iter().min_by_key(effort) else {
            return world.say("there is no lift");
        };
        world.say(format_args!("{} calls lift {} to {}", person.name, lift.number, person.from));
        lift.calls.borrow_mut().push_back(person);
        if lift.state.get() == State::Waiting {
            lift.next(world);
        }
    }
}

impl Lift {
    fn next(self: &Rc<Self>, world: &mut World) {
        let aim = self.inside.borrow().first().map(|person| person.to);
        let aim = aim.or_else(|| self.calls.borrow().front().map(|person| person.from));
        let (here, state) = (self.floor.get(), self.state.get());
        match (aim, state) {
            (None, _) => self.state.set(State::Waiting),
            (Some(to), State::Open { since }) if to != here && world.now.0 - since.0 < 3 => {
                self.later(world, 1, Lift::next);
            }
            (Some(to), _) if to == here => {
                self.state.set(State::Open { since: world.now });
                self.later(world, 2, Lift::exchange);
            }
            (Some(to), _) => {
                self.state.set(State::Moving { to });
                self.later(world, 4, Lift::pass);
            }
        }
    }

    fn later(self: &Rc<Self>, world: &mut World, seconds: u32, what: fn(&Rc<Self>, &mut World)) {
        let lift = Rc::downgrade(self);
        world.after(seconds, move |world| {
            if let Some(lift) = lift.upgrade() {
                what(&lift, world);
            }
        });
    }

    fn pass(self: &Rc<Self>, world: &mut World) {
        let State::Moving { to } = self.state.get() else {
            unreachable!("only a lift that moves passes a floor");
        };
        self.floor.set(self.floor.get() + (to - self.floor.get()).signum());
        self.next(world);
    }

    fn exchange(self: &Rc<Self>, world: &mut World) {
        let here = self.floor.get();
        let left: Vec<Rc<Person>> = {
            let mut inside = self.inside.borrow_mut();
            let (left, stay) = inside.drain(..).partition(|person| person.to == here);
            *inside = stay;
            left
        };
        let mut entered = Vec::new();
        self.calls.borrow_mut().retain(|person| {
            let is_here = person.from == here;
            if is_here {
                entered.push(Rc::clone(person));
            }
            !is_here
        });
        for (people, does) in [(&left, "leaves"), (&entered, "enters")] {
            for person in people {
                world.say(format_args!("{} {does} lift {} on {here}", person.name, self.number));
            }
        }
        self.inside.borrow_mut().append(&mut entered);
        self.next(world);
    }
}

impl Drop for House {
    fn drop(&mut self) {
        println!("{} with {} lifts is gone", self.name, self.lifts.get_mut().len());
    }
}

pub fn main() {
    let house = House::new("tower", -1..=9, 2);
    let mut world = World::default();
    let people = [("ann", 0, 0, 5), ("bob", 3, 0, 7), ("cid", 4, 5, -1), ("dan", 9, 8, 12), ("eve", 15, 7, 0)];
    for (name, at, from, to) in people {
        let house = Rc::clone(&house);
        world.after(at, move |world| house.call(world, Person { name, from, to }));
    }
    let events = world.run();
    world.log.iter().for_each(|line| println!("{line}"));
    println!("{events} events until {}", world.now);
    let lifts = house.lifts.borrow();
    for lift in lifts.iter() {
        let home = lift.house.upgrade().map_or_else(|| "nowhere".to_string(), |house| house.name.to_lowercase());
        println!("lift {} of {home} is {:?} on {}", lift.number, lift.state.get(), lift.floor.get());
    }
    drop(lifts);
    println!("{} owner, {} lifts know it", Rc::strong_count(&house), Rc::weak_count(&house));
}
