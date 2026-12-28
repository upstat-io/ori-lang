//! Builds a graph from code that runs step by step, with variables that change, branches, loops and jumps out of both.
//!
//! A graph has no jumps, so code that leaves a branch or a loop early becomes data. Every place that code can jump to has
//! a number. Where ways with different goals meet, each of them gives the number of its goal as a result, and a choice
//! asks whether that is here. If not, the number is handed on to whatever ends next around it. Each block only asks
//! about itself, so the graph stays in proportion to the code, however many blocks lie inside each other.
//!
//! Where only one way leads on to the code that follows, no number is needed: that code goes straight into the region
//! where this way ends. Where all other ways end the program, not even that is needed: whatever they give is never
//! looked at, so the choice ends and the code goes on behind it. A thousand checks in a row therefore lie side by side
//! and not inside each other.
//!
//! The code is also noted as it runs: in stretches without a choice, with the ways from each to the next, and with what
//! happens to the variables in each. So a check can follow the program, although the graph has no jumps.
//!
//! Regions that the code has left, but that have not ended yet, lie in one list, the inner ones behind the outer ones.
//! How many of them lead to a goal is counted along the way. So no step has to look at everything around it.

use crate::Op;
use crate::build::{Builder, Choice, Loop, Rows};
use crate::graph::{EventKind, GraphRef, NONE, Region, Type, Value};

/// Something that changes while the code runs: a variable, the state, or a result on its way out.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Slot(u32);

impl Slot {
    fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy)]
struct SlotState {
    held: Held,
    /// The number of the variable, if it is one that the program declares.
    local: Option<u32>,
    /// The last stretch in which the program gives it another value than its declaration does.
    changed: Option<u32>,
    /// The search that has come across this slot last.
    seen: u32,
}

/// What a slot holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Held {
    /// None if it has never been set.
    value: Value,
    /// Whether an event says so, if the slot is that of a variable. Where ways meet, none does before the code goes on.
    is_told: bool,
}

impl Held {
    const NOTHING: Held = Held { value: Value::NONE, is_told: true };
}

/// A block or loop that code can jump out of, or a loop whose next round it can jump to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Target(u32);

/// Where code jumps to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Exit {
    /// Behind the block or loop.
    Out(Target),
    /// To the next round of the loop.
    Again(Target),
    /// Nowhere. The program ends, or runs forever, before it gets here.
    Never,
}

/// How things stood where something began that code can jump out of.
#[derive(Clone, Copy)]
struct Start {
    /// How many changes there had been. A jump only has to hand over what has changed since.
    changes: usize,
    /// How many slots there were. Later ones belong to code that is over where a jump leads.
    slots: usize,
    /// The open region that was being filled.
    region: usize,
    /// How many regions were open. Later ones lie inside.
    open: usize,
    /// How many ways led out of the open regions. Later ones begin inside.
    ways: usize,
    /// How long the list of goals was. What comes later belongs to regions inside.
    goals: usize,
}

/// A place that code can jump to, as the number that stands for it in the graph.
///
/// Of two that can still be jumped to, the one further out has the lower number. Where a block ends, nothing leads to
/// places inside of it any more, so the place behind it has the highest number that is left.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Goal(u32);

impl Goal {
    fn behind(target: Target) -> Goal {
        Goal(2 * target.0)
    }

    fn next_round(target: Target) -> Goal {
        Goal(2 * target.0 + 1)
    }

    fn target(self) -> Target {
        Target(self.0 / 2)
    }

    fn index(self) -> usize {
        self.0 as usize
    }
}

/// How code gets to a goal.
#[derive(Clone, Copy)]
struct Arrival {
    /// How many of the open regions lead there.
    ways: usize,
    /// The one of them that was left last.
    region: usize,
    /// The last of the jumps that lead there.
    jump: u32,
}

/// A jump of the program to a goal.
#[derive(Clone, Copy)]
struct Jump {
    /// The stretch that ends with it.
    from: u32,
    /// The jump to the same goal before this one.
    before: u32,
}

/// Says that the code from here on is never reached.
#[derive(Debug)]
#[must_use = "the block around it has to know that its end is not reached"]
pub struct Left(());

/// A region that has not ended yet.
#[derive(Debug)]
struct Open {
    region: Region,
    end: End,
}

/// How an open region goes on.
#[derive(Debug)]
enum End {
    /// It is being filled, or waits for it.
    Unknown,
    Leaf(Leaf),
    /// Its last node is a choice, whose regions are open as well.
    Choice(Choice),
}

/// The end of a region that the code has left.
#[derive(Clone, Copy, Debug)]
struct Leaf {
    /// Where it leads, in order. Nowhere if the program ends before.
    goals: Rows,
    /// If there is more than one goal, the number of the one that it leads to when the code runs.
    number: Option<Value>,
    /// What the slots hold that have changed and matter at one of the goals, in the order of the slots.
    values: Rows,
}

/// An unfinished block that code can jump out of.
#[must_use = "a block has to be ended"]
#[derive(Debug)]
pub struct Block(Target);

impl Block {
    /// What to jump to with [`Exit::Out`].
    pub fn target(&self) -> Target {
        self.0
    }
}

/// An unfinished choice between regions.
#[must_use = "a fork has to be joined"]
pub struct Fork {
    choice: Choice,
    /// The stretch that ends with it.
    from: u32,
    /// Where all regions meet that are not left for somewhere else.
    behind: Target,
}

/// An unfinished loop.
#[must_use = "a loop has to be ended"]
pub struct Round {
    body: Loop,
    target: Target,
    /// The slots that go round, in the order of the loop's arguments.
    slots: Vec<Slot>,
    /// The stretch that every round begins with.
    start: u32,
}

impl Round {
    /// What to jump to with [`Exit::Out`] and [`Exit::Again`].
    pub fn target(&self) -> Target {
        self.target
    }
}

/// What every region has to give where several ways meet.
struct Wanted {
    /// The next round of the loop that ends here, if one does. Then the first result says whether a way leads there.
    again: Option<Goal>,
    slots: Vec<(Slot, Type)>,
    /// Where the ways lead that go on from here, in order. If there is more than one, the last result is its number.
    goals: Vec<Goal>,
}

/// A [`Builder`] with a memory of what every variable holds.
pub struct Flow {
    pub builder: Builder,
    slots: Vec<SlotState>,
    /// How often slots have been searched for.
    searches: u32,
    /// What slots held before they were set, so that the next branch starts from there again.
    changes: Vec<(Slot, Held)>,
    /// One for each target.
    starts: Vec<Start>,
    /// One for each goal, so two for each target.
    arrivals: Vec<Arrival>,
    jumps: Vec<Jump>,
    open: Vec<Open>,
    /// The open region that is being filled.
    here: usize,
    /// How many ways lead out of the open regions: one for each goal of each leaf.
    ways: usize,
    /// The goals of all open leaves, one after another.
    goals: Vec<Goal>,
    /// The values of all leaves, one after another.
    values: Vec<(Slot, Held)>,
}

impl Default for Flow {
    fn default() -> Self {
        Self::new()
    }
}

impl Flow {
    /// The order of effects.
    pub const STATE: Slot = Slot(0);
    /// What the function gives back.
    pub const RESULT: Slot = Slot(1);
    /// The end of the function.
    pub const FUNCTION: Target = Target(0);

    pub fn new() -> Self {
        let mut flow = Flow {
            builder: Builder::new(),
            slots: vec![],
            searches: 0,
            changes: vec![],
            starts: vec![],
            arrivals: vec![],
            jumps: vec![],
            open: vec![],
            here: 0,
            ways: 0,
            goals: vec![],
            values: vec![],
        };
        flow.start();
        flow
    }

    /// Forgets everything but the memory it lay in, and starts a function.
    pub fn restart(&mut self) {
        self.builder.restart();
        self.slots.clear();
        self.searches = 0;
        self.changes.clear();
        self.starts.clear();
        self.arrivals.clear();
        self.jumps.clear();
        self.open.clear();
        self.ways = 0;
        self.goals.clear();
        self.values.clear();
        self.start();
    }

    fn start(&mut self) {
        self.slot();
        self.slot();
        self.wait_for([self.builder.here()]);
        self.fill(0);
        self.new_target();
    }

    /// Adds a slot for something that is not a variable of the program.
    pub fn slot(&mut self) -> Slot {
        self.slots.push(SlotState { held: Held::NOTHING, local: None, changed: None, seen: 0 });
        Slot(self.slots.len() as u32 - 1)
    }

    /// Declares a variable, which has no value yet.
    pub fn declare(&mut self, name: &str, ty: Type, mutable: bool) -> Slot {
        let local = self.builder.local(name, ty, mutable, None);
        self.builder.event(EventKind::Declare, local, None);
        let slot = self.slot();
        self.slots[slot.index()].local = Some(local);
        slot
    }

    /// Declares the variable that names the parameter with this number, and starts with its value.
    pub fn declare_parameter(&mut self, at: u32, name: &str, ty: Type, mutable: bool, value: Value) -> Slot {
        let local = self.builder.local(name, ty, mutable, Some(at));
        self.builder.event(EventKind::Declare, local, Some(value));
        let slot = self.slot();
        self.slots[slot.index()].local = Some(local);
        self.set(slot, value);
        slot
    }

    /// Whether the slot is that of a variable.
    pub fn is_variable(&self, slot: Slot) -> bool {
        self.slots[slot.index()].local.is_some()
    }

    fn local(&self, slot: Slot) -> u32 {
        self.slots[slot.index()].local.expect("the program only knows variables")
    }

    /// Gives a variable a value, as its declaration says.
    pub fn init(&mut self, slot: Slot, value: Value) {
        self.give(slot, EventKind::Init, value);
    }

    /// Gives a variable a value, as the program says.
    pub fn assign(&mut self, slot: Slot, value: Value) {
        self.change(slot, EventKind::Assign, value);
    }

    /// Gives a variable its next value, which the program has made out of the one that it holds.
    pub fn update(&mut self, slot: Slot, value: Value) {
        self.change(slot, EventKind::Update, value);
    }

    fn change(&mut self, slot: Slot, how: EventKind, value: Value) {
        self.slots[slot.index()].changed = Some(self.builder.last_stretch());
        self.give(slot, how, value);
    }

    fn give(&mut self, slot: Slot, how: EventKind, value: Value) {
        self.builder.event(how, self.local(slot), Some(value));
        self.set(slot, value);
    }

    /// Reads a variable, as the program says.
    pub fn read(&mut self, slot: Slot) -> Value {
        let value = self.held(slot);
        self.builder.event(EventKind::Read, self.local(slot), Some(value));
        value
    }

    /// Notes that the program names a variable without looking at its value.
    pub fn mention(&mut self, slot: Slot) {
        self.builder.event(EventKind::Mention, self.local(slot), None);
    }

    /// What a variable holds here, without a trace in the graph. That is something undefined if it has never been set.
    pub fn held(&mut self, slot: Slot) -> Value {
        self.get(slot).unwrap_or_else(|| {
            let ty = self.builder.local_type(self.local(slot));
            self.builder.value(Op::Undef, &[], ty)
        })
    }

    /// Changes what a slot holds, without a trace in the graph.
    pub fn set(&mut self, slot: Slot, value: Value) {
        self.hold(slot, Held { value, is_told: true });
    }

    fn hold(&mut self, slot: Slot, held: Held) {
        let old = std::mem::replace(&mut self.slots[slot.index()].held, held);
        self.changes.push((slot, old));
    }

    /// What the slot holds here. `None` if it has never been set.
    pub fn get(&self, slot: Slot) -> Option<Value> {
        Some(self.slots[slot.index()].held.value).filter(|value| !value.is_none())
    }

    /// The order of effects up to here.
    pub fn state(&self) -> Value {
        self.get(Self::STATE).expect("the state is set before any code")
    }

    /// Ends the program if a condition holds. Whatever uses `guarded` afterwards must not run before that is certain, so
    /// it has to use what is returned instead.
    pub fn abort_if(&mut self, condition: Value, guarded: Option<Value>) -> Option<Value> {
        let ty = self.builder.state_type();
        let state = self.state();
        let choice = self.builder.begin_choice(condition, 2);
        let (goes_on, ends) = (choice.region(0), choice.region(1));
        self.builder.go_to(ends);
        let ended = self.builder.value(Op::Abort, &[state], ty);
        if let Some(value) = guarded {
            let nothing = self.builder.value(Op::Undef, &[], self.builder.type_of(value));
            self.builder.end_region(goes_on, &[state, value]);
            self.builder.end_region(ends, &[ended, nothing]);
        } else {
            self.builder.end_region(goes_on, &[state]);
            self.builder.end_region(ends, &[ended]);
        }
        let node = self.builder.end_choice(choice);
        self.set(Self::STATE, self.builder.output(node, 0));
        guarded.map(|_| self.builder.output(node, 1))
    }

    /// Leaves the code here.
    pub fn jump(&mut self, exit: Exit) -> Left {
        self.go_to(exit);
        Left(())
    }

    /// Lets the code go on where this exit leads.
    fn go_to(&mut self, exit: Exit) {
        let goal = match exit {
            Exit::Out(target) => Some(Goal::behind(target)),
            Exit::Again(target) => Some(Goal::next_round(target)),
            Exit::Never => None,
        };
        let first = self.goals.len();
        self.goals.extend(goal);
        self.leave_for(Rows::since(first, self.goals.len()), None);
        if let Some(goal) = goal {
            let jump = self.jumps.len() as u32;
            let before = std::mem::replace(&mut self.arrivals[goal.index()].jump, jump);
            self.jumps.push(Jump { from: self.builder.last_stretch(), before });
        }
    }

    /// Leaves the region that is being filled for one of these goals.
    fn leave_for(&mut self, goals: Rows, number: Option<Value>) {
        let values = self.hand_over(goals);
        for goal in &self.goals[goals.range()] {
            let arrival = &mut self.arrivals[goal.index()];
            arrival.ways += 1;
            arrival.region = self.here;
        }
        self.ways += goals.len();
        let end = &mut self.open[self.here].end;
        assert!(matches!(end, End::Unknown), "code cannot go on where it has been left");
        *end = End::Leaf(Leaf { goals, number, values });
    }

    /// Writes down what the slots hold that the code at one of these goals can look at. Ones that have not changed may be
    /// among them.
    fn hand_over(&mut self, goals: Rows) -> Rows {
        let goals = &self.goals[goals.range()];
        let (visible, first) = (self.visible(goals), self.values.len());
        let Some(outermost) = goals.first() else {
            // Even the end of the program has its place in the order of effects.
            self.values.push((Self::STATE, self.slots[Self::STATE.index()].held));
            return Rows::since(first, self.values.len());
        };
        let changes = &self.changes[self.start_of(outermost.target()).changes..];
        if visible <= changes.len() {
            let slots = self.slots[..visible].iter().enumerate().map(|(at, slot)| (Slot(at as u32), slot.held));
            self.values.extend(slots.filter(|(_, held)| !held.value.is_none()));
        } else {
            self.searches += 1;
            for (slot, _) in changes.iter().filter(|(slot, _)| slot.index() < visible) {
                let state = &mut self.slots[slot.index()];
                if std::mem::replace(&mut state.seen, self.searches) != self.searches {
                    self.values.push((*slot, state.held));
                }
            }
            self.values[first..].sort_unstable_by_key(|(slot, _)| *slot);
        }
        Rows::since(first, self.values.len())
    }

    /// How many slots, from the first one on, the code at one of these goals can look at.
    fn visible(&self, goals: &[Goal]) -> usize {
        goals.last().map_or(Self::STATE.index() + 1, |innermost| self.start_of(innermost.target()).slots)
    }

    /// What was handed over for a slot.
    fn handed(&self, values: Rows, slot: Slot) -> Option<Held> {
        let values = &self.values[values.range()];
        values.binary_search_by_key(&slot, |(slot, _)| *slot).ok().map(|at| values[at].1)
    }

    /// Adds something that code can jump out of and that begins here.
    fn new_target(&mut self) -> Target {
        self.starts.push(Start {
            changes: self.changes.len(),
            slots: self.slots.len(),
            region: self.here,
            open: self.open.len(),
            ways: self.ways,
            goals: self.goals.len(),
        });
        self.arrivals.extend([Arrival { ways: 0, region: 0, jump: NONE }; 2]);
        Target(self.starts.len() as u32 - 1)
    }

    fn start_of(&self, target: Target) -> Start {
        self.starts[target.0 as usize]
    }

    /// Adds regions that are to be filled.
    fn wait_for(&mut self, regions: impl IntoIterator<Item = Region>) {
        self.open.extend(regions.into_iter().map(|region| Open { region, end: End::Unknown }));
    }

    /// Goes into an open region.
    fn fill(&mut self, open: usize) {
        self.here = open;
        self.builder.go_to(self.open[open].region);
    }

    /// Begins a block that code can jump out of.
    pub fn begin_block(&mut self) -> Block {
        Block(self.new_target())
    }

    /// Ends a block and goes on behind it. Fails if nothing leads there.
    pub fn end_block(&mut self, block: Block, result: Result<(), Left>) -> Result<(), Left> {
        self.end(block.0, result);
        self.go_on(block.0)
    }

    /// Begins a choice between regions, one for each value that `selector` can have from 0 on.
    pub fn fork(&mut self, selector: Value, regions: usize) -> Fork {
        let behind = self.new_target();
        let choice = self.builder.begin_choice(selector, regions);
        self.wait_for((0..regions).map(|at| choice.region(at)));
        Fork { choice, from: self.builder.last_stretch(), behind }
    }

    /// Goes into a region of a choice. All of them have to be filled, in any order, and nothing may change in between.
    pub fn enter(&mut self, fork: &Fork, region: usize) {
        let start = self.start_of(fork.behind);
        assert_eq!(self.changes.len(), start.changes, "every region of a fork begins with the same");
        self.fill(start.open + region);
        let stretch = self.builder.begin_stretch();
        self.builder.way(fork.from, Some(stretch));
    }

    /// Ends the region that [`Flow::enter`] went into.
    pub fn leave(&mut self, fork: &Fork, result: Result<(), Left>) {
        self.end(fork.behind, result);
    }

    /// Goes on where the regions of a choice meet. Fails if none of them gets there.
    pub fn join(&mut self, fork: Fork) -> Result<(), Left> {
        let around = self.start_of(fork.behind).region;
        self.open[around].end = End::Choice(fork.choice);
        self.go_on(fork.behind)
    }

    /// Begins a loop and goes into its body. `changing` are the slots that hold something now and that the body changes.
    /// The state always goes round with them.
    pub fn begin_loop(&mut self, changing: &[Slot]) -> Round {
        let target = self.new_target();
        let all = || [Self::STATE].into_iter().chain(changing.iter().copied());
        let held = |slot| self.get(slot).expect("what goes round a loop has a value at its start");
        let start: Vec<Value> = all().map(held).collect();
        let body = self.builder.begin_loop(&start);
        self.wait_for([body.region]);
        self.fill(self.open.len() - 1);
        let before = self.builder.last_stretch();
        let start = self.builder.begin_stretch();
        self.builder.way(before, Some(start));
        let slots: Vec<Slot> = all().collect();
        for (slot, value) in slots.iter().zip(body.args()) {
            self.hold(*slot, Held { value, is_told: false });
        }
        self.tell(target);
        Round { body, target, slots, start }
    }

    /// Ends the body of a loop and goes on behind the loop. Fails if nothing leads there.
    pub fn end_loop(&mut self, round: Round, result: Result<(), Left>) -> Result<(), Left> {
        let Round { body, target, slots, start: first } = round;
        if result.is_ok() {
            self.go_to(Exit::Again(target));
        }
        self.restore(target);
        let (again, start) = (Goal::next_round(target), self.start_of(target));
        self.lead(again, Some(first));

        // The slots that go round come first, in the order of the loop's arguments.
        let types = body.args().map(|argument| self.builder.type_of(argument));
        let slots: Vec<(Slot, Type)> = slots.into_iter().zip(types).collect();
        let carried = slots.len();
        let wanted = self.wanted(start.open, start.open + 1, Some(again), slots);
        // Until a variable has the value of its declaration, nothing in the loop can look at it.
        let is_forgotten =
            |(slot, _): &(Slot, Type)| self.get(*slot).is_some() && self.slots[slot.index()].changed >= Some(first);
        let is_known = !wanted.slots[carried..].iter().any(is_forgotten);
        assert!(is_known, "a loop has to say beforehand which variables it changes");

        let results = self.close(start.open, start.open + 1, &wanted);
        self.open.truncate(start.open);
        self.goals.truncate(start.goals);
        self.here = start.region;
        let (next, last) = results[1..].split_at(carried);
        let node = self.builder.end_loop(body, results[0], next, last);
        let outputs: Vec<Value> = self.builder.outputs(node).collect();
        self.meet(wanted, &outputs, Goal::behind(target))
    }

    /// Ends the function. `ty` is the type of its result. The graph stays here until the next function is started.
    pub fn finish(&mut self, result: Result<(), Left>, ty: Type) -> GraphRef<'_> {
        self.end(Self::FUNCTION, result);
        self.lead(Goal::behind(Self::FUNCTION), None);
        let state = self.builder.state_type();
        let slots = vec![(Self::RESULT, ty), (Self::STATE, state)];
        let start = self.start_of(Self::FUNCTION);
        let results = self.close(start.region, start.open, &Wanted { again: None, slots, goals: vec![] });
        self.builder.finish(&results)
    }

    /// Ends a block, or a region of a choice. Where the code reaches its end, it goes on behind it.
    fn end(&mut self, target: Target, result: Result<(), Left>) {
        if result.is_ok() {
            self.go_to(Exit::Out(target));
        }
        self.restore(target);
    }

    /// Lets the slots hold again what they held where something began.
    fn restore(&mut self, target: Target) {
        for (slot, held) in self.changes.drain(self.starts[target.0 as usize].changes..).rev() {
            self.slots[slot.index()].held = held;
        }
    }

    /// Goes on behind a block or a choice, in one place, although several ways may lead there. Fails if none does.
    fn go_on(&mut self, target: Target) -> Result<(), Left> {
        let (here, start) = (Goal::behind(target), self.start_of(target));
        let Arrival { ways, region, .. } = self.arrivals[here.index()];
        let others = self.ways - start.ways - ways;
        match ways {
            0 => Err(Left(())),
            1 if others > 0 || region == start.region => {
                self.follow(region, here);
                self.arrive(here);
                Ok(())
            }
            _ => {
                let mut wanted = self.wanted(start.region, start.open, None, vec![]);
                // What each region hands over is in order already, and only this way of sorting makes use of that.
                wanted.slots.sort();
                let results = self.close(start.region, start.open, &wanted);
                self.goals.truncate(start.goals);
                self.here = start.region;
                self.meet(wanted, &results, here)
            }
        }
    }

    /// Takes over what several ways gave, and goes on at a goal. Fails if none of them leads there.
    fn meet(&mut self, wanted: Wanted, given: &[Value], here: Goal) -> Result<(), Left> {
        for ((slot, _), value) in wanted.slots.iter().zip(given) {
            self.hold(*slot, Held { value: *value, is_told: false });
        }
        if wanted.goals != [here] {
            let number = given.last().copied().filter(|_| wanted.goals.len() > 1);
            let first = self.goals.len();
            self.goals.extend(wanted.goals);
            self.leave_for(Rows::since(first, self.goals.len()), number);
            if self.arrivals[here.index()].ways == 0 {
                return Err(Left(()));
            }
            self.follow(self.here, here);
        }
        self.arrive(here);
        Ok(())
    }

    /// Goes back into a region that leads to a goal.
    fn follow(&mut self, open: usize, here: Goal) {
        self.fill(open);
        let End::Leaf(leaf) = std::mem::replace(&mut self.open[open].end, End::Unknown) else {
            unreachable!("only a region that the code has left leads to a goal")
        };
        self.forget(leaf.goals);
        for at in leaf.values.range() {
            let (slot, held) = self.values[at];
            if self.slots[slot.index()].held != held {
                self.hold(slot, held);
            }
        }
        if let Some(number) = leaf.number {
            let is_here = self.is_at(number, here);
            let choice = self.builder.begin_choice(is_here, 2);
            let inner = self.open.len();
            self.wait_for([choice.region(0), choice.region(1)]);
            self.open[open].end = End::Choice(choice);
            self.fill(inner);
            let others = leaf.goals.without_last();
            self.leave_for(others, (others.len() > 1).then_some(number));
            self.fill(inner + 1);
        }
    }

    /// Takes the ways off the count that led from a region to these goals.
    fn forget(&mut self, goals: Rows) {
        for goal in &self.goals[goals.range()] {
            self.arrivals[goal.index()].ways -= 1;
        }
        self.ways -= goals.len();
    }

    /// Whether this is the goal that a number stands for.
    fn is_at(&mut self, number: Value, goal: Goal) -> Value {
        let (way, boolean) = (self.builder.way_type(), self.builder.bool_type());
        let goal = self.builder.constant(way, goal.0.into());
        self.builder.value(Op::Eq, &[number, goal], boolean)
    }

    /// What an open region and all those from `inner` on have to give so that nothing gets lost where they meet: the
    /// given slots, and any other that holds something else at one of the ends than it does here.
    fn wanted(&mut self, open: usize, inner: usize, again: Option<Goal>, mut slots: Vec<(Slot, Type)>) -> Wanted {
        self.searches += 1;
        for (slot, _) in &slots {
            self.slots[slot.index()].seen = self.searches;
        }
        let mut goals = vec![];
        for Open { end, .. } in self.open[open..=open].iter().chain(&self.open[inner..]) {
            let End::Leaf(leaf) = end else { continue };
            goals.extend(self.goals[leaf.goals.range()].iter().filter(|goal| Some(**goal) != again));
            for (slot, Held { value, .. }) in &self.values[leaf.values.range()] {
                let state = &mut self.slots[slot.index()];
                if state.held.value != *value && state.seen != self.searches {
                    state.seen = self.searches;
                    slots.push((*slot, self.builder.type_of(*value)));
                }
            }
        }
        goals.sort_unstable();
        goals.dedup();
        Wanted { again, slots, goals }
    }

    /// Ends all open regions from `inner` on, and tells what another one, around them, gives then.
    fn close(&mut self, open: usize, inner: usize, wanted: &Wanted) -> Vec<Value> {
        while self.open.len() > inner {
            let Open { region, end } = self.open.pop().expect("there are more");
            let results = self.results(region, end, wanted);
            self.builder.end_region(region, &results);
        }
        let Open { region, end } = &mut self.open[open];
        let (region, end) = (*region, std::mem::replace(end, End::Unknown));
        self.results(region, end, wanted)
    }

    fn results(&mut self, region: Region, end: End, wanted: &Wanted) -> Vec<Value> {
        let leaf = match end {
            End::Unknown => panic!("every region of a fork has to be filled"),
            End::Choice(choice) => {
                let node = self.builder.end_choice(choice);
                return self.builder.outputs(node).collect();
            }
            End::Leaf(leaf) => leaf,
        };
        self.builder.go_to(region);
        self.forget(leaf.goals);
        let goals = &self.goals[leaf.goals.range()];
        let (innermost, visible) = (goals.last().copied(), self.visible(goals));
        let mut results = Vec::with_capacity(wanted.slots.len() + 2);
        if let Some(again) = wanted.again {
            let can_go_round = innermost == Some(again);
            results.push(match leaf.number {
                Some(number) if can_go_round => self.is_at(number, again),
                _ => {
                    let boolean = self.builder.bool_type();
                    self.builder.constant(boolean, can_go_round.into())
                }
            });
        }
        for (slot, ty) in &wanted.slots {
            let handed = self.handed(leaf.values, *slot).map(|held| held.value);
            let value = handed.or_else(|| self.get(*slot).filter(|_| slot.index() < visible));
            results.push(value.unwrap_or_else(|| self.builder.value(Op::Undef, &[], *ty)));
        }
        if wanted.goals.len() > 1 {
            let way = self.builder.way_type();
            results.push(match (leaf.number, innermost) {
                (Some(number), _) => number,
                (None, Some(goal)) if wanted.again != Some(goal) => self.builder.constant(way, goal.0.into()),
                // Nobody asks where this way leads.
                (None, _) => self.builder.value(Op::Undef, &[], way),
            });
        }
        results
    }

    /// Goes on at a goal with a stretch that every jump there leads to.
    fn arrive(&mut self, here: Goal) {
        let Jump { from, before } = self.jumps[self.arrivals[here.index()].jump as usize];
        // Where nothing leads here but the code right before, that just goes on.
        let goes_on = before == NONE && from == self.builder.last_stretch() && self.builder.is_in(from);
        if !goes_on {
            let stretch = self.builder.begin_stretch();
            self.lead(here, Some(stretch));
        }
        self.tell(here.target());
    }

    /// Notes for every jump to a goal that it leads to this stretch, or that the function ends there.
    fn lead(&mut self, goal: Goal, to: Option<u32>) {
        let mut next = self.arrivals[goal.index()].jump;
        while next != NONE {
            let Jump { from, before } = self.jumps[next as usize];
            self.builder.way(from, to);
            next = before;
        }
    }

    /// Notes what the variables hold that have changed since something began, where no event says so yet.
    fn tell(&mut self, since: Target) {
        for at in self.start_of(since).changes..self.changes.len() {
            let SlotState { held, local, .. } = &mut self.slots[self.changes[at].0.index()];
            if let Some(local) = *local
                && !std::mem::replace(&mut held.is_told, true)
            {
                self.builder.event(EventKind::Merge, local, Some(held.value));
            }
        }
    }
}
