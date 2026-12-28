//! What a function says about its variables and could leave out: variables that nothing looks at, values that nothing
//! looks at, and `mut` where nothing changes.
//!
//! The rules are those of rustc's lints. A program can turn each of them into an error, so what is needless has to be the
//! same for both, also where one could know more.

use ori_graph::{Def, Event, EventKind, Op, Span};

use crate::variables::{Variables, gives_value, is_change};
use crate::ways::{Change, Neighbours, TOGETHER, backward};

/// What a function could do without.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Needless {
    /// The variable. Nothing looks at it.
    Variable,
    /// What a parameter holds at the beginning. Nothing looks at that.
    Argument,
    /// The value that the variable gets at this place. Nothing looks at it.
    Value {
        given: Span,
        /// The place behind it where the variable gets another value instead, if there is one.
        next: Option<Span>,
    },
    /// The `mut` of the variable. It never gets another value than its first.
    Mut,
}

/// A place that gives a variable a value.
#[derive(Clone, Copy)]
struct Write {
    local: u32,
    kind: EventKind,
    span: Span,
    stretch: u32,
    /// The number of its event.
    at: u32,
    /// Whether anything can look at the value.
    is_needed: bool,
}

impl Variables<'_> {
    /// Everything that the function could do without, with the number of the variable that it is about.
    pub fn needless(&self) -> Vec<(u32, Needless)> {
        let unread = self.those(|local, story| !story.is_read && !story.is_mentioned && self.is_there_for_use(local));
        let mut found: Vec<(u32, Needless)> = unread.into_iter().map(|local| (local, Needless::Variable)).collect();
        found.extend(self.needless_values());
        found.extend(self.needless_mut().into_iter().map(|local| (local, Needless::Mut)));
        found
    }

    fn name(&self, local: u32) -> &str {
        self.graph.text_of(self.graph.local_name[local as usize])
    }

    /// An underscore in front of its name says that nothing may look at a variable, and `self` has to be there.
    fn is_there_for_use(&self, local: u32) -> bool {
        let name = self.name(local);
        !name.starts_with('_') && name != "self"
    }

    /// The `mut` variables that never get a value where they can have one already. One that never gets any is left out.
    fn needless_mut(&self) -> Vec<u32> {
        let mut fixed = self.those(|local, story| {
            // One that is declared with a value has it wherever it gets another.
            story.starts != story.changes && self.is_mutable(local) && !self.name(local).starts_with('_')
        });
        let late: Vec<u32> = fixed.iter().copied().filter(|local| self.story(*local).changes).collect();
        self.follow(&late, |_, _, event, held| {
            if is_change(event.kind) && held.is_set {
                fixed.retain(|local| *local != event.local);
            }
        });
        fixed
    }

    /// The values that nothing looks at, of variables that get others than those of their declaration. If there is no
    /// other, whatever looks at the variable looks at these.
    fn needless_values(&self) -> Vec<(u32, Needless)> {
        let changing = self.those(|local, story| story.changes && self.is_there_for_use(local));
        let mut writes: Vec<Write> = changing.chunks(TOGETHER).flat_map(|group| self.writes(group)).collect();
        if writes.iter().all(|write| write.is_needed) {
            return vec![];
        }
        let behind = Neighbours::behind(self.graph);
        let order = behind.order();
        let place = |write: &Write| (order[write.stretch as usize], write.at);
        // A macro can repeat the code that it is given. That is still one place in the source, and then it is enough if
        // one of the values is needed.
        writes.sort_unstable_by_key(|write| (write.local, write.span.0, place(write)));
        writes.dedup_by(|later, kept| {
            let is_same = (later.local, later.span) == (kept.local, kept.span);
            if is_same {
                *kept = Write { is_needed: kept.is_needed || later.is_needed, ..*later };
            }
            is_same
        });
        // The declaration of a variable that nothing looks at is needless as a whole.
        writes.retain(|write| {
            is_change(write.kind) || self.story(write.local).is_read || self.story(write.local).is_mentioned
        });
        writes.sort_unstable_by_key(|write| (write.local, place(write)));

        let mut found = vec![];
        for (at, write) in writes.iter().enumerate().filter(|(_, write)| !write.is_needed) {
            let needless = match write.kind {
                EventKind::Declare => Needless::Argument,
                _ => Needless::Value { given: write.span, next: next(&behind, write, &writes[at + 1..]) },
            };
            found.push((write.local, needless));
        }
        found
    }

    /// Every place that gives one of these variables a value.
    fn writes(&self, group: &[u32]) -> Vec<Write> {
        let effects =
            |stretch| self.events_of(group, stretch).rev().map(|(_, event, variable)| self.effect(&event, variable));
        let changes: Vec<Change> =
            self.stretches().map(|stretch| effects(stretch).fold(Change::default(), Change::then)).collect();
        let mut writes = vec![];
        for (stretch, mut needed) in self.stretches().zip(backward(self.graph, &changes)) {
            for (at, event, variable) in self.events_of(group, stretch).rev() {
                if gives_value(&event) {
                    let Event { kind, local, span, .. } = event;
                    writes.push(Write { local, kind, span, stretch, at, is_needed: needed & variable != 0 });
                }
                needed = self.effect(&event, variable).of(needed);
            }
        }
        writes
    }

    /// What an event does to whether the value of its variable is needed, seen from behind.
    fn effect(&self, event: &Event, variable: u64) -> Change {
        match event.kind {
            EventKind::Read | EventKind::Mention => Change { takes: 0, gives: variable },
            // Where a call gives it, the value from the round before is not needed either. But rustc does not see that.
            EventKind::Init if self.is_from_call(event) => Change::default(),
            EventKind::Init | EventKind::Assign => Change { takes: variable, gives: 0 },
            // `x += 1` looks at `x` for nothing but `x`.
            EventKind::Update | EventKind::Declare | EventKind::Merge => Change::default(),
        }
    }

    /// Whether a value comes straight from a call, and is neither made out of what that gives nor was kept before.
    fn is_from_call(&self, event: &Event) -> bool {
        let g = self.graph;
        let Def::Output(maker, _) = g.def(event.value) else { return false };
        g.op(maker) == Op::Call
            && g.node_span[maker.index()] == event.span
            && g.type_of(event.value) == g.local_type[event.local as usize]
    }
}

/// The first of the later places that gives the same variable a value and that the code can get to.
fn next(behind: &Neighbours, write: &Write, later: &[Write]) -> Option<Span> {
    let same = later.iter().take_while(|later| later.local == write.local);
    let mut same = same.peekable();
    if same.peek()?.stretch == write.stretch {
        return same.next().map(|next| next.span);
    }
    let can_follow = behind.all_of(write.stretch);
    same.find(|later| can_follow[later.stretch as usize]).map(|next| next.span)
}
