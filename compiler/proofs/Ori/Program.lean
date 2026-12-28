import Ori.Compute
import Ori.Order
import Ori.Prune

/-!
# What the compiler does to a program keeps the program's meaning

What is modelled: the operations of the compiler's graphs as the machine runs them that the compiler is tested with, calls
from one function to another, and calls out of the program, whose answers depend on what has been done to the world
before.

What differs is said where running a function is described.
-/

namespace Ori

variable {S : Type}

/-- What a node does besides choosing and looping. -/
inductive Work where
  | const (bits : Word)
  | undef
  | tuple
  | number (op : Op) (of result : Number)
  | call (symbol : String)
  | abort
  deriving Repr

/-- What a value of a running program holds. -/
inductive Datum (S : Type) where
  | bits (word : Word)
  /-- The state: everything that has been done to the world so far. -/
  | state (world : S)

/-- How a program ends itself, and what it has done to the world until then. -/
inductive End (S : Type) where
  | abort (world : S)
  /-- It calls a function that nobody knows. -/
  | unknown (symbol : String) (world : S)

/-- What the program reaches outside of itself: what a function gives for some arguments, and what it does to the world.

@contract run.world specifies -/
abbrev World (S : Type) := String → List Word → S → Option (Word × S)

/-- A program knows its functions by their symbols. -/
abbrev Program := String → Option (Function Work)

abbrev Callee (S : Type) := String → List Word → S → Run (End S) (List (Held (Datum S)))

def Datum.number : Datum S → Option Nat
  | .bits word => some word.toNat
  | .state _ => none

/-- The bits of some values, if all of them are defined. -/
def words : List (Held (Datum S)) → Option (List Word)
  | [] => some []
  | some (.bits word) :: others => (words others).map (word :: ·)
  | _ :: _ => none

/-- What a node gives for what it gets. The state is the last input of a call, and the function that it calls the first.

@contract run.operation specifies -/
def operate (callee : Callee S) : Work → List (Held (Datum S)) → Run (End S) (List (Held (Datum S)))
  | .const bits, _ => pure [some (.bits bits)]
  | .undef, _ => pure [none]
  | .tuple, _ => pure [some (.bits 0)]
  | .number op of result, given =>
    let computed := match words given with
      | some [a] => compute op of result a 0
      | some [a, b] => compute op of result a b
      | _ => none
    match computed with
    | some (first, second) => pure [some (.bits first), some (.bits second)]
    | none => stop .undefined
  | .call symbol, given =>
    match given.getLast?, words given.tail.dropLast with
    | some (some (.state world)), some arguments => callee symbol arguments world
    | _, _ => stop .undefined
  | .abort, given =>
    match given with
    | [some (.state world)] => stop (.ended (.abort world))
    | _ => stop .undefined

/-- What can end the program. -/
def Work.ends : Work → Bool
  | .call _ | .abort => true
  | _ => false

/-- Calls a function that the program does not have. -/
def outside (world : World S) : Callee S :=
  fun symbol arguments state =>
    match world symbol arguments state with
    | some (bits, state) => pure [some (.bits bits), some (.state state)]
    | none => stop (.ended (.unknown symbol state))

/-- Calls a function. No more than `depth` calls may be nested. What a function refers to has no bits of its own.

@contract run.call specifies -/
def call (program : Program) (world : World S) : Nat → Callee S
  | 0, symbol, arguments, state =>
    match program symbol with
    | none => outside world symbol arguments state
    | some _ => stop .depth
  | depth + 1, symbol, arguments, state =>
    match program symbol with
    | none => outside world symbol arguments state
    | some function =>
      function.run ⟨operate (call program world depth), Datum.number⟩ (some (.bits 0))
        (arguments.map (fun word => some (.bits word)) ++ [some (.state state)])

/-! ## The machine keeps to what is asked of it -/

theorem outside_frugal (world : World S) (symbol : String) (arguments : List Word) (state : S) :
    Frugal (outside world symbol arguments state) := by
  unfold outside
  split
  · exact Frugal.pure _
  · exact Frugal.stop _

theorem operate_steady {callee : Callee S} (frugal : ∀ symbol arguments state, Frugal (callee symbol arguments state)) :
    Machine.Steady ⟨operate callee, Datum.number⟩ Work.ends where
  frugal work given := by
    cases work <;> simp only [operate]
    case const | undef | tuple => exact Frugal.pure _
    case number =>
      split
      · exact Frugal.pure _
      · exact Frugal.stop _
    case call =>
      split
      · exact frugal _ _ _
      · exact Frugal.stop _
    case abort =>
      split
      · exact Frugal.stop _
      · exact Frugal.stop _
  silent work given quiet := by
    cases work <;> simp only [operate, Work.ends, reduceCtorEq] at quiet ⊢
    case const | undef | tuple => exact Silent.pure _
    case number =>
      split
      · exact Silent.pure _
      · exact Silent.stop (by simp)

theorem call_frugal (program : Program) (world : World S) :
    ∀ depth symbol arguments state, Frugal (call program world depth symbol arguments state)
  | 0, _, _, _ => by
    unfold call
    split
    · exact outside_frugal world _ _ _
    · exact Frugal.stop _
  | depth + 1, _, _, _ => by
    unfold call
    split
    · exact outside_frugal world _ _ _
    · exact Frugal.run (operate_steady (call_frugal program world depth)) _ _

theorem Follows.refl_of_outside (world : World S) (symbol : String) (arguments : List Word) (state : S) :
    Follows id (outside world symbol arguments state) (outside world symbol arguments state) := by
  unfold outside
  split
  · exact Follows.pure _
  · intro _ _ _
    rfl

theorem operate_replaces {callee callee' : Callee S}
    (follows : ∀ symbol arguments state, Follows id (callee symbol arguments state) (callee' symbol arguments state)) :
    Machine.Replaces ⟨operate callee', Datum.number⟩ ⟨operate callee, Datum.number⟩ where
  work work given := by
    cases work <;> simp only [operate]
    case const | undef | tuple => exact Follows.pure _
    case number =>
      split
      · exact Follows.pure _
      · exact Follows.stop _ (by simp)
    case call =>
      split
      · exact follows _ _ _
      · exact Follows.stop _ (by simp)
    case abort =>
      split
      · intro _ _ _
        rfl
      · exact Follows.stop _ (by simp)
  number := rfl

/-! ## The fact that the compiler relies on -/

/-- A program with only what the pass leaves of each function.

@contract prune.program specifies -/
def Program.prune (program : Program) : Program :=
  fun symbol => (program symbol).map Function.prune

/-- Pruning every function of a program keeps the program's meaning. If calling a function gives a result, then calling it
in the pruned program gives the same and has done the same to the world, in no more steps. If the call ends the program,
then it does so in the pruned one as well, in the same way and after the same has been done to the world. That asks for one
thing, that the calls and aborts of each function stay. They do where one line of states leads through all of them.

@contract run.world proves
@contract run.call proves
@contract prune.program proves -/
theorem call_prune (program : Program) (world : World S)
    (stay : ∀ symbol function, program symbol = some function →
      endsStay Work.ends function.live.has function.body = true) :
    ∀ depth symbol arguments state,
      Follows id (call program world depth symbol arguments state) (call program.prune world depth symbol arguments state)
  | 0, symbol, arguments, state => by
    unfold call Program.prune
    cases found : program symbol with
    | none => exact Follows.refl_of_outside world _ _ _
    | some function => exact Follows.stop _ (by simp)
  | depth + 1, symbol, arguments, state => by
    have deeper := call_prune program world stay depth
    unfold call
    simp only [Program.prune]
    cases found : program symbol with
    | none => exact Follows.refl_of_outside world _ _ _
    | some function =>
      exact Function.run_prune (operate_steady (call_frugal program world depth)) (operate_replaces deeper) function
        (stay symbol function found) _ _

/-! ## Nothing is missing, however deep the calls -/

/-- How many outputs a node can have. -/
def Work.gives : Work → Nat
  | .number .. | .call _ => 2
  | _ => 1

/-- Whether a function passes the check: everything is made before it is used, every node gets as much for its outputs as it
has of them, and the function gives two values, which are a result and the state. That the second one is the state, and no
other, is a matter of types, which the compiler checks and this does not model.

@contract check.whole specifies -/
def Function.isChecked (function : Function Work) : Bool :=
  function.isInOrder && isShaped Work.gives function.body && resultCount function.body == 2

/-- @contract run.operation proves -/
theorem operate_sound {callee : Callee S} (complete : ∀ symbol arguments state, Complete (callee symbol arguments state))
    (gives : ∀ symbol arguments state, Gives (callee symbol arguments state) (·.length = 2)) :
    Machine.Sound ⟨operate callee, Datum.number⟩ Work.gives where
  complete work given := by
    cases work <;> simp only [operate]
    case const | undef | tuple => exact Complete.pure _
    case number =>
      split
      · exact Complete.pure _
      · exact Complete.stop (by simp)
    case call =>
      split
      · exact complete _ _ _
      · exact Complete.stop (by simp)
    case abort => split <;> exact Complete.stop (by simp)
  enough work given := by
    cases work <;> simp only [operate, Work.gives]
    case const | undef | tuple => exact Gives.pure (Nat.le_refl _)
    case number =>
      split
      · exact Gives.pure (Nat.le_refl _)
      · exact Gives.stop
    case call =>
      split
      · exact fun steps result left same => Nat.le_of_eq (gives _ _ _ steps result left same).symm
      · exact Gives.stop
    case abort => split <;> exact Gives.stop

theorem outside_complete (world : World S) (symbol : String) (arguments : List Word) (state : S) :
    Complete (outside world symbol arguments state)
      ∧ Gives (outside world symbol arguments state) (·.length = 2) := by
  unfold outside
  split
  · exact ⟨Complete.pure _, Gives.pure rfl⟩
  · exact ⟨Complete.stop (by simp), Gives.stop⟩

/-- A program whose functions pass the check never uses a value that has not been made.

@contract run.call proves
@contract check.whole proves -/
theorem call_complete (program : Program) (world : World S)
    (checked : ∀ symbol function, program symbol = some function → function.isChecked = true) :
    ∀ depth symbol arguments state, Complete (call program world depth symbol arguments state)
      ∧ Gives (call program world depth symbol arguments state) (·.length = 2)
  | 0, symbol, arguments, state => by
    unfold call
    split
    · exact outside_complete world _ _ _
    · exact ⟨Complete.stop (by simp), Gives.stop⟩
  | depth + 1, symbol, arguments, state => by
    have deeper := call_complete program world checked depth
    unfold call
    split
    · exact outside_complete world _ _ _
    · next function found =>
      have passed := checked symbol function found
      simp only [Function.isChecked, Bool.and_eq_true, beq_iff_eq] at passed
      constructor
      · exact function.nothing_missing
          (operate_sound (fun _ _ _ => (deeper _ _ _).1) fun _ _ _ => (deeper _ _ _).2) passed.1.1 passed.1.2 _ _
      · have gives := run_gives ⟨operate (call program world depth), Datum.number⟩ function.body
          (function.start (some (.bits 0)) (arguments.map (fun word => some (.bits word)) ++ [some (.state state)]))
        rw [passed.2] at gives
        exact gives

end Ori
