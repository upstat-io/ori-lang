//! What happens to the variables of a function: whether every one has a value when it is read, and whether only `mut` ones
//! are given a second value.
//!
//! The graph notes what the code does to each variable, stretch by stretch, and the ways between the stretches. What a
//! variable can be at some place follows from what happens on the ways there.

use std::collections::BTreeSet;
use std::ops::Range;

use ori_graph::{Event, EventKind, GraphRef, Span};

use crate::ways::{Change, Neighbours, TOGETHER, forward};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Problem {
    /// The variable is read, and has no value yet on some way there.
    Unset,
    /// The variable is given a value, was declared without `mut`, and can have one already.
    SetAgain,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Finding {
    pub problem: Problem,
    pub local: u32,
    pub span: Span,
    /// Where the variable can have got a value on the ways that lead here, in the order of the source.
    pub earlier: Vec<Span>,
}

/// What a function does with a variable, wherever it does it.
#[derive(Clone, Copy, Default)]
pub(crate) struct Story {
    /// It has a value from its declaration on.
    pub starts: bool,
    /// It is given a value after its declaration.
    pub changes: bool,
    pub is_read: bool,
    pub is_mentioned: bool,
}

/// What a variable can be at some place. Where ways meet, both can be true.
#[derive(Clone, Copy)]
pub(crate) struct Held {
    /// It can be without a value.
    pub is_unset: bool,
    /// It can have one.
    pub is_set: bool,
}

/// The variables of a function and what happens to them.
pub struct Variables<'g> {
    pub(crate) graph: &'g GraphRef<'g>,
    /// By variable.
    stories: Vec<Story>,
}

impl<'g> Variables<'g> {
    pub fn new(graph: &'g GraphRef<'g>) -> Variables<'g> {
        let mut stories = vec![Story::default(); graph.local_name.len()];
        for event in graph.events() {
            let story = &mut stories[event.local as usize];
            match event.kind {
                EventKind::Declare => story.starts |= gives_value(&event),
                EventKind::Init => story.starts = true,
                EventKind::Assign | EventKind::Update => story.changes = true,
                EventKind::Read => story.is_read = true,
                EventKind::Mention => story.is_mentioned = true,
                EventKind::Merge => {}
            }
        }
        Variables { graph, stories }
    }

    pub(crate) fn story(&self, local: u32) -> Story {
        self.stories[local as usize]
    }

    pub(crate) fn is_mutable(&self, local: u32) -> bool {
        self.graph.local_mutable[local as usize] != 0
    }

    /// The numbers of those variables for which this holds, in order.
    pub(crate) fn those(&self, wanted: impl Fn(u32, Story) -> bool) -> Vec<u32> {
        (0..).zip(&self.stories).filter(|(local, story)| wanted(*local, **story)).map(|(local, _)| local).collect()
    }

    /// Everything that is wrong with how the function sets and reads its variables, in the order of the source. Of all
    /// reads of a variable without a value only the first is named.
    pub fn mistakes(&self) -> Vec<Finding> {
        // In most functions every variable is declared with its value, and only `mut` ones get another. Nothing can be
        // wrong with those.
        let risky = self.those(|local, story| match story.starts {
            true => story.changes && !self.is_mutable(local),
            false => story.changes || story.is_read,
        });
        let mut found: Vec<(u32, u32, Problem)> = vec![];
        let mut named = BTreeSet::new();
        self.follow(&risky, |at, stretch, event, held| {
            let is_read = matches!(event.kind, EventKind::Read | EventKind::Update);
            if is_read && held.is_unset && named.insert(event.local) {
                found.push((at, stretch, Problem::Unset));
            }
            if is_change(event.kind) && held.is_set && !self.is_mutable(event.local) {
                found.push((at, stretch, Problem::SetAgain));
            }
        });
        if found.is_empty() {
            return vec![];
        }
        found.sort_by_key(|(at, ..)| *at);
        let before = Neighbours::before(self.graph);
        let findings = found.into_iter().map(|(at, stretch, problem)| {
            let Event { local, span, .. } = self.graph.event(at);
            Finding { problem, local, span, earlier: self.given_before(&before, at, stretch) }
        });
        findings.collect()
    }

    /// Goes through everything that happens to some of the variables, whose numbers ascend, and shows what each can be
    /// before: the number of the event, its stretch, the event itself, and what its variable can be there.
    pub(crate) fn follow(&self, variables: &[u32], mut look: impl FnMut(u32, u32, &Event, Held)) {
        // Two things can hold for each variable.
        for group in variables.chunks(TOGETHER / 2) {
            let effects = |stretch| self.events_of(group, stretch).map(|(_, event, variable)| effect(&event, variable));
            let changes: Vec<Change> =
                self.stretches().map(|stretch| effects(stretch).fold(Change::default(), Change::then)).collect();
            let held = forward(self.graph, &changes);
            for (stretch, mut held) in self.stretches().zip(held) {
                for (at, event, variable) in self.events_of(group, stretch) {
                    let [unset, set] = both(variable);
                    look(at, stretch, &event, Held { is_unset: held & unset != 0, is_set: held & set != 0 });
                    held = effect(&event, variable).of(held);
                }
            }
        }
    }

    pub(crate) fn stretches(&self) -> Range<u32> {
        0..self.graph.stretch_region.len() as u32
    }

    /// What happens in a stretch to the variables of a group, whose numbers ascend: the number of each event, the event,
    /// and the bit that stands for its variable.
    pub(crate) fn events_of(&self, group: &[u32], stretch: u32) -> impl DoubleEndedIterator<Item = (u32, Event, u64)> {
        self.graph.events_in(stretch).filter_map(move |at| {
            let event = self.graph.event(at);
            Some((at, event, 1 << group.binary_search(&event.local).ok()?))
        })
    }

    /// Where the variable of an event can have got a value before it, in the order of the source.
    fn given_before(&self, before: &Neighbours, at: u32, stretch: u32) -> Vec<Span> {
        let local = self.graph.event(at).local;
        let (mut found, mut seen, mut open) = (BTreeSet::new(), BTreeSet::new(), vec![(stretch, at)]);
        while let Some((stretch, end)) = open.pop() {
            let events = (self.graph.events_in(stretch).start..end).rev().map(|at| (at, self.graph.event(at)));
            let mut is_declared = false;
            for (at, event) in events.filter(|(_, event)| event.local == local) {
                if gives_value(&event) {
                    found.insert(at);
                }
                // Before that, the variable was not there, or it was that of another round.
                if event.kind == EventKind::Declare {
                    is_declared = true;
                    break;
                }
            }
            if !is_declared {
                let more = before.of(stretch).iter().filter(|from| seen.insert(**from));
                open.extend(more.map(|from| (*from, self.graph.events_in(*from).end)));
            }
        }
        let place = |event: Event| match event.kind {
            EventKind::Init => self.graph.local_span[event.local as usize],
            _ => event.span,
        };
        let mut places: Vec<Span> = found.into_iter().map(|at| place(self.graph.event(at))).collect();
        // A declaration can give its value on several ways.
        places.dedup();
        places
    }
}

/// The bits that stand for the two things that can hold for a variable: that it can be without a value, and that it can
/// have one.
fn both(variable: u64) -> [u64; 2] {
    [variable, variable << (TOGETHER / 2)]
}

/// What an event does to these two.
fn effect(event: &Event, variable: u64) -> Change {
    let [unset, set] = both(variable);
    match event.kind {
        _ if gives_value(event) => Change { takes: unset, gives: set },
        EventKind::Declare => Change { takes: set, gives: unset },
        _ => Change::default(),
    }
}

/// Whether the variable has a value from this event on, whatever it was before.
pub(crate) fn gives_value(event: &Event) -> bool {
    match event.kind {
        EventKind::Declare => !event.value.is_none(),
        EventKind::Init | EventKind::Assign | EventKind::Update => true,
        EventKind::Read | EventKind::Mention | EventKind::Merge => false,
    }
}

/// Whether the program changes the variable with this, after its declaration.
pub(crate) fn is_change(kind: EventKind) -> bool {
    matches!(kind, EventKind::Assign | EventKind::Update)
}
