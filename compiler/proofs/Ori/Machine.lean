import Ori.Graph

/-!
# What running a function means

What is modelled: the machine that the compiler is tested with. It runs the nodes of a region in their order, takes a step
for each of them and for each round of a loop, hands the results of a region to the outputs of its node, and stops where a
value that it needs is not defined.

What differs: the Rust code keeps what all values of a function hold in one table, also those of a region that is over.
Here a region hands over nothing but its results. That makes no difference for a graph that the compiler accepts, because
nobody can see into a region from outside. And the state, which gives effects their order, holds here what has been done
to the world so far, while the Rust code changes the world in place. That makes no difference as long as there is one line
of states through the function. Whether both agree is what the comparison with the Rust code finds out.
-/

namespace Ori

variable {Work V End α β : Type}

/-- What a value holds. It is `none` for a value that is not defined, as that of a variable that was declared without. -/
abbrev Held (V : Type) := Option V

/-- What the values hold that have been made so far, and can be seen. -/
abbrev Known (V : Type) := Value → Option (Held V)

/-- Why a run ended without a result.

@contract run.trouble specifies -/
inductive Trouble (End : Type) where
  /-- The program ended itself. -/
  | ended (how : End)
  /-- An operation got a value that is not defined, or is not defined for the values it got. -/
  | undefined
  /-- It has run for as long as it was allowed to. -/
  | steps
  /-- Its calls are nested as deeply as they are allowed to be. -/
  | depth
  /-- Something was used that has not been made. The Rust code takes such a value for one that is not defined. -/
  | missing (value : Value)
  deriving Repr, DecidableEq

/-- A part of a run. It takes the number of steps that are left, and gives a result and the steps that are left then. -/
def Run (End α : Type) := Nat → Except (Trouble End) (α × Nat)

instance : Monad (Run End) where
  pure result := fun steps => .ok (result, steps)
  bind first others := fun steps =>
    match first steps with
    | .ok (result, left) => others result left
    | .error trouble => .error trouble

/-- Ends the run. -/
def stop (trouble : Trouble End) : Run End α :=
  fun _ => .error trouble

/-- Takes a step, if one is left. -/
def spend : Run End Unit
  | 0 => .error .steps
  | left + 1 => .ok ((), left)

/-- What some values hold. -/
def look (known : Known V) : List Value → Run End (List (Held V))
  | [] => pure []
  | value :: others =>
    match known value with
    | none => stop (.missing value)
    | some held => do return held :: (← look known others)

/-- Hands values on.

@contract run.pass specifies -/
def learn (known : Known V) : List Value → List (Held V) → Known V
  | value :: values, held :: helds => learn (fun other => if other = value then some held else known other) values helds
  | _, _ => known

/-- What can be done besides choosing and looping. -/
structure Machine (Work V End : Type) where
  work : Work → List (Held V) → Run End (List (Held V))
  /-- The number that a value is, to choose a region by it or to go round a loop once more. -/
  number : V → Option Nat

/-- The number that the first of some values holds. -/
def Machine.count (machine : Machine Work V End) : List (Held V) → Run End Nat
  | some value :: _ =>
    match machine.number value with
    | some number => pure number
    | none => stop .undefined
  | _ => stop .undefined

/-- Goes round a loop, whose region is `once`. Each round takes a step, so there are never more than `most` of them if that
is the number of steps that are left. -/
def rounds (machine : Machine Work V End) (once : List (Held V) → Run End (List (Held V))) :
    Nat → List (Held V) → Run End (List (Held V))
  | 0, _ => stop .steps
  | most + 1, helds => do
    spend
    let results ← once helds
    if (← machine.count results) = 0 then return results.tail else rounds machine once most results.tail

mutual

/-- Runs what is left of a region, and gives what its results hold.

@contract run.region specifies -/
def run (machine : Machine Work V End) : Region Work → Known V → Run End (List (Held V))
  | .gives results, known => look known results
  | .plain work inputs outputs next, known => do
    spend
    let helds ← machine.work work (← look known inputs)
    run machine next (learn known outputs helds)
  | .choice selector regions outputs next, known => do
    spend
    let taken ← machine.count (← look known [selector])
    let helds ← runNth machine regions taken known
    run machine next (learn known outputs helds)
  | .loop variables body next, known => do
    spend
    let start ← look known (variables.map (·.input))
    let once := fun helds => run machine body (learn known (variables.map (·.argument)) helds)
    let helds ← fun steps => rounds machine once steps start steps
    run machine next (learn known (variables.map (·.output)) helds)

/-- Runs one of several regions. -/
def runNth (machine : Machine Work V End) : List (Region Work) → Nat → Known V → Run End (List (Held V))
  | [], _, _ => stop .undefined
  | region :: _, 0, known => run machine region known
  | _ :: others, at_ + 1, known => runNth machine others at_ known

end

/-- What a function knows when it starts: `referred` for everything that it refers to, and what its parameters are given. A
parameter that is given nothing is not defined. -/
def Function.start (function : Function Work) (referred : Held V) (given : List (Held V)) : Known V :=
  let filled := given ++ List.replicate (function.parameters.length - given.length) none
  learn (learn (fun _ => none) function.context (function.context.map fun _ => referred)) function.parameters filled

/-- Runs a whole function. -/
def Function.run (function : Function Work) (machine : Machine Work V End) (referred : Held V) (given : List (Held V)) :
    Run End (List (Held V)) :=
  Ori.run machine function.body (function.start referred given)

end Ori
