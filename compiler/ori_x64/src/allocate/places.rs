//! What a row of places holds at the point of the program that is being looked at.
//!
//! On a way of a choice, a place is free if only the other ways need what it holds. Nobody goes through all places to
//! find these: in a function with many values and many ways, hardly any of them are ever asked for. So a place is looked
//! at when somebody wants to know about it.

use ori_graph::{Places as Part, Value};

use crate::lives::{Lives, Reads};

/// What a place holds.
#[derive(Clone, Copy, Debug)]
pub struct Held {
    pub value: Value,
    /// The first place in the function's order from which on nobody needs the value any more.
    pub until: u32,
    /// How many ways there were around the point where that was found out.
    ways: u32,
}

impl Held {
    /// Until later than any place that can be asked about before the current way or round is over.
    pub const ALWAYS: u32 = u32::MAX;

    const NOTHING: Held = Held { value: Value::NONE, until: 0, ways: 0 };
}

/// A way of a choice that the walk is inside of.
struct Way {
    part: Part,
    /// The first place behind the choice.
    behind: u32,
    /// How things were in front of it.
    changes: usize,
    soonest: u32,
}

/// Places of one kind, each with its number. All changes can be taken back.
#[derive(Default)]
pub struct Places {
    held: Vec<Held>,
    /// What places held before they changed, in the order of the changes.
    changes: Vec<(usize, Held)>,
    /// None of them is free before this.
    soonest: u32,
    /// The outermost one first.
    ways: Vec<Way>,
    /// By read, for the last one inside of a choice: whether the value is needed behind the choice, once that is known.
    is_needed: Vec<Option<bool>>,
    /// The reads for which that is just being found out.
    asked: Vec<usize>,
}

impl Places {
    /// Forgets everything but the memory it lay in, and starts with as many places, all of them free.
    pub fn restart(&mut self, count: usize) {
        self.held.clear();
        self.held.resize(count, Held::NOTHING);
        self.changes.clear();
        self.soonest = 0;
        self.is_needed.clear();
    }

    pub fn len(&self) -> usize {
        self.held.len()
    }

    /// Goes into a way of a choice.
    pub fn enter(&mut self, part: Part, behind: u32) {
        self.ways.push(Way { part, behind, changes: self.changes.len(), soonest: self.soonest });
        self.soonest = 0;
    }

    /// Leaves the way that was entered last, and takes back everything that has changed since then.
    pub fn leave(&mut self, lives_there: impl Fn(Value, usize) -> bool) {
        if let Some(way) = self.ways.pop() {
            self.soonest = way.soonest;
            self.take_back(way.changes, lives_there);
        }
    }

    /// What a place holds, and until when, as things are on the innermost way.
    pub fn held(&mut self, lives: &Lives, place: usize) -> Held {
        let known = self.held[place];
        let ways = &self.ways[known.ways as usize..];
        let (Some(outermost), Some(innermost)) = (ways.first(), ways.last()) else { return known };
        // What is needed behind the outermost choice is needed on all ways in there.
        if known.until == 0 || known.until > outermost.behind {
            return known;
        }
        let (part, reads) = (innermost.part, lives.reads(known.value));
        let next = reads.before(part.last + 1);
        let is_needed = next < reads.places.len() && self.is_needed_behind(known, reads, next);
        let until = if is_needed { Held::ALWAYS } else { reads.end(next, part) };
        let held = Held { until, ways: self.ways.len() as u32, ..known };
        self.change(place, held);
        held
    }

    /// Whether what a place holds is still read once the program has left the innermost way. `next` is the number of the
    /// first read behind that.
    fn is_needed_behind(&mut self, held: Held, reads: Reads, mut next: usize) -> bool {
        let ways = &self.ways[held.ways as usize..];
        let is_needed = loop {
            let Some(place) = reads.places.get(next).filter(|place| **place < held.until) else { break false };
            let way = &ways[ways.partition_point(|way| way.part.contains(*place))];
            if way.behind <= *place {
                break true;
            }
            // Another way of the same choice reads it there. So the question is whether anybody does behind the choice.
            next = reads.before(way.behind);
            let last = reads.first + next - 1;
            if self.is_needed.len() <= last {
                self.is_needed.resize(last + 1, None);
            }
            match self.is_needed[last] {
                Some(is_needed) => break is_needed,
                None => self.asked.push(last),
            }
        };
        for last in self.asked.drain(..) {
            self.is_needed[last] = Some(is_needed);
        }
        is_needed
    }

    /// Whether a value that is there from `made` on can take a place.
    pub fn is_free(&mut self, lives: &Lives, place: usize, made: u32) -> bool {
        self.held[place].until <= made || self.held(lives, place).until <= made
    }

    /// Whether the place of what a value becomes at the end of its region is free for the value itself, which is there
    /// from `made` on. Behind the region, the place belongs to what the value has become, so nobody has to look there.
    pub fn is_free_to_end(&self, lives: &Lives, place: usize, made: u32) -> bool {
        let Held { value, until, ways } = self.held[place];
        let innermost = self.ways[ways as usize..].last();
        until <= made || innermost.is_some_and(|way| !lives.is_read(value, made, way.part.last))
    }

    /// The last place that is free, or one that is known to be.
    pub fn last_free(&mut self, lives: &Lives, made: u32) -> Option<usize> {
        if made < self.soonest {
            return None;
        }
        let known = self.held.iter().rposition(|held| held.until <= made);
        let last = known.or_else(|| (0..self.len()).rev().find(|place| self.is_free(lives, *place, made)));
        if last.is_none() {
            self.soonest = self.held.iter().map(|held| held.until).min().unwrap_or(0);
        }
        last
    }

    /// Changes what a place holds. The one behind the last place is a new one.
    pub fn set(&mut self, place: usize, value: Value, until: u32) {
        if place == self.held.len() {
            self.held.push(Held::NOTHING);
        }
        self.change(place, Held { value, until, ways: self.ways.len() as u32 });
    }

    fn change(&mut self, place: usize, held: Held) {
        self.soonest = self.soonest.min(held.until);
        let old = std::mem::replace(&mut self.held[place], held);
        self.changes.push((place, old));
    }

    /// How many changes there have been, for [`Places::take_back`].
    pub fn changes(&self) -> usize {
        self.changes.len()
    }

    /// Takes back all changes but the first so many. A value that does not live in its old place any more does not come
    /// back.
    pub fn take_back(&mut self, changes: usize, lives_there: impl Fn(Value, usize) -> bool) {
        for (place, old) in self.changes.drain(changes..).rev() {
            let held = if old.until > 0 && lives_there(old.value, place) { old } else { Held::NOTHING };
            self.soonest = self.soonest.min(held.until);
            self.held[place] = held;
        }
    }
}
