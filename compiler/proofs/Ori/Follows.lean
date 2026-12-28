import Ori.Machine

/-!
# What one run says about another

A pass changes a function, and running it must still mean the same. This file says what that is, and that it carries over
from the parts of a run to the whole.
-/

namespace Ori

variable {Work V End α β γ δ : Type}

/-- Whether `after` does what `before` does, of which `kept` is what somebody still looks at. If `before` gives a result,
so does `after`, and it never needs more steps. If `before` ends the program, `after` ends it in the same way. Where
`before` ran out of steps or met a value that is not defined, it had no meaning that could be kept. -/
def Follows (kept : α → β) (before : Run End α) (after : Run End β) : Prop :=
  ∀ steps more, steps ≤ more →
    match before steps with
    | .ok (result, left) => ∃ rest, left ≤ rest ∧ after more = .ok (kept result, rest)
    | .error (.ended how) => after more = .error (.ended how)
    | .error _ => True

/-- Whether a part of a run never has more steps left than it started with. -/
def Frugal (part : Run End α) : Prop :=
  ∀ steps result left, part steps = .ok (result, left) → left ≤ steps

/-- Whether a part of a run never ends the program. -/
def Silent (part : Run End α) : Prop :=
  ∀ steps how, part steps ≠ .error (.ended how)

/-! ## Parts that follow each other -/

theorem bind_apply (first : Run End α) (others : α → Run End β) (steps : Nat) :
    (first >>= others) steps =
      match first steps with
      | .ok (result, left) => others result left
      | .error trouble => .error trouble :=
  rfl

theorem Follows.pure {kept : α → β} (result : α) : Follows (End := End) kept (pure result) (pure (kept result)) :=
  fun _ more enough => ⟨more, enough, rfl⟩

theorem Follows.stop {kept : α → β} {trouble : Trouble End} (after : Run End β) (silent : ∀ how, trouble ≠ .ended how) :
    Follows kept (stop trouble) after := by
  intro steps more _
  cases trouble with
  | ended how => exact absurd rfl (silent how)
  | _ => trivial

theorem Follows.spend : Follows (End := End) id spend spend := by
  intro steps more enough
  match steps, more with
  | 0, _ => trivial
  | steps + 1, more + 1 => exact ⟨more, by omega, rfl⟩

theorem Follows.bind {kept : α → β} {kept' : γ → δ} {first : Run End α} {first' : Run End β} {others : α → Run End γ}
    {others' : β → Run End δ} (start : Follows kept first first')
    (goesOn : ∀ result, Follows kept' (others result) (others' (kept result))) :
    Follows kept' (first >>= others) (first' >>= others') := by
  intro steps more enough
  have started := start steps more enough
  rw [bind_apply, bind_apply]
  match done : first steps with
  | .ok (result, left) =>
    rw [done] at started
    obtain ⟨rest, enough', same⟩ := started
    simp only [same]
    exact goesOn result left rest enough'
  | .error (.ended how) =>
    rw [done] at started
    simp only [started]
  | .error .undefined | .error .steps | .error .depth | .error (.missing _) => trivial

/-- Something that is done with a result can be left out if nobody looks at what it does. -/
theorem Follows.unseen {kept : α → β} {kept' : γ → β} {first : Run End α} {after : Run End β} {change : α → γ}
    (start : Follows kept first after) (same : ∀ result, kept' (change result) = kept result) :
    Follows kept' (first >>= fun result => Pure.pure (change result)) after := by
  intro steps more enough
  have started := start steps more enough
  rw [bind_apply]
  match done : first steps with
  | .ok (result, left) =>
    rw [done] at started
    obtain ⟨rest, enough', given⟩ := started
    exact ⟨rest, enough', by rw [given, same]⟩
  | .error (.ended how) =>
    rw [done] at started
    exact started
  | .error .undefined | .error .steps | .error .depth | .error (.missing _) => trivial

/-- What nobody looks at can be left out, unless it ends the program. -/
theorem Follows.skip {kept : α → β} {dead : Run End γ} {others : γ → Run End α} {after : Run End β}
    (frugal : Frugal dead) (silent : Silent dead) (goesOn : ∀ result, Follows kept (others result) after) :
    Follows kept (dead >>= others) after := by
  intro steps more enough
  rw [bind_apply]
  match done : dead steps with
  | .ok (result, left) =>
    exact goesOn result left more (Nat.le_trans (frugal steps result left done) enough)
  | .error (.ended how) => exact absurd done (silent steps how)
  | .error .undefined | .error .steps | .error .depth | .error (.missing _) => trivial

/-! ## Steps never come back -/

theorem Frugal.pure (result : α) : Frugal (End := End) (pure result) := by
  intro steps _ left same
  cases same
  exact Nat.le_refl _

theorem Frugal.stop (trouble : Trouble End) : Frugal (α := α) (stop trouble) := by
  intro _ _ _ same
  cases same

theorem Frugal.spend : Frugal (End := End) spend := by
  intro steps _ left same
  match steps with
  | 0 => cases same
  | steps + 1 =>
    cases same
    omega

theorem Frugal.bind {first : Run End α} {others : α → Run End β} (start : Frugal first)
    (goesOn : ∀ result, Frugal (others result)) : Frugal (first >>= others) := by
  intro steps result left same
  rw [bind_apply] at same
  match done : first steps with
  | .ok (between, rest) =>
    rw [done] at same
    exact Nat.le_trans (goesOn between rest result left same) (start steps between rest done)
  | .error _ =>
    rw [done] at same
    cases same

/-! ## What cannot end the program -/

theorem Silent.pure (result : α) : Silent (End := End) (pure result) := by
  intro _ _ same
  cases same

theorem Silent.stop {trouble : Trouble End} (silent : ∀ how, trouble ≠ .ended how) : Silent (α := α) (stop trouble) := by
  intro _ how same
  cases same
  exact silent how rfl

theorem Silent.spend : Silent (End := End) spend := by
  intro steps _ same
  cases steps <;> cases same

theorem Silent.bind {first : Run End α} {others : α → Run End β} (start : Silent first)
    (goesOn : ∀ result, Silent (others result)) : Silent (first >>= others) := by
  intro steps how same
  rw [bind_apply] at same
  match done : first steps with
  | .ok (between, rest) =>
    rw [done] at same
    exact goesOn between rest how same
  | .error trouble =>
    rw [done] at same
    cases same
    exact start steps how done

/-! ## What a machine must keep to -/

/-- What is asked of a machine: that its operations never give steps back, and that only those which `ends` names can end
the program. -/
structure Machine.Steady (machine : Machine Work V End) (ends : Work → Bool) : Prop where
  frugal : ∀ work given, Frugal (machine.work work given)
  silent : ∀ work given, ends work = false → Silent (machine.work work given)

/-- Whether one machine may stand in for another one. -/
structure Machine.Replaces (machine' machine : Machine Work V End) : Prop where
  work : ∀ work given, Follows id (machine.work work given) (machine'.work work given)
  number : machine'.number = machine.number

theorem Frugal.look (known : Known V) : ∀ values, Frugal (End := End) (look known values)
  | [] => Frugal.pure _
  | value :: others => by
    unfold Ori.look
    split
    · exact Frugal.stop _
    · exact Frugal.bind (Frugal.look known others) fun _ => Frugal.pure _

theorem Silent.look (known : Known V) : ∀ values, Silent (End := End) (look known values)
  | [] => Silent.pure _
  | value :: others => by
    unfold Ori.look
    split
    · exact Silent.stop (by simp)
    · exact Silent.bind (Silent.look known others) fun _ => Silent.pure _

theorem Frugal.count (machine : Machine Work V End) (helds : List (Held V)) : Frugal (machine.count helds) := by
  unfold Machine.count
  split
  · split
    · exact Frugal.pure _
    · exact Frugal.stop _
  · exact Frugal.stop _

theorem Silent.count (machine : Machine Work V End) (helds : List (Held V)) : Silent (machine.count helds) := by
  unfold Machine.count
  split
  · split
    · exact Silent.pure _
    · exact Silent.stop (by simp)
  · exact Silent.stop (by simp)

theorem Frugal.rounds {machine : Machine Work V End} {once : List (Held V) → Run End (List (Held V))}
    (frugal : ∀ helds, Frugal (once helds)) : ∀ most helds, Frugal (rounds machine once most helds)
  | 0, _ => Frugal.stop _
  | most + 1, helds => by
    unfold Ori.rounds
    refine Frugal.bind Frugal.spend fun _ => Frugal.bind (frugal helds) fun results => ?_
    refine Frugal.bind (Frugal.count machine results) fun number => ?_
    split
    · exact Frugal.pure _
    · exact Frugal.rounds frugal most _

theorem Silent.rounds {machine : Machine Work V End} {once : List (Held V) → Run End (List (Held V))}
    (silent : ∀ helds, Silent (once helds)) : ∀ most helds, Silent (rounds machine once most helds)
  | 0, _ => Silent.stop (by simp)
  | most + 1, helds => by
    unfold Ori.rounds
    refine Silent.bind Silent.spend fun _ => Silent.bind (silent helds) fun results => ?_
    refine Silent.bind (Silent.count machine results) fun number => ?_
    split
    · exact Silent.pure _
    · exact Silent.rounds silent most _

mutual

theorem Frugal.run {machine : Machine Work V End} {ends : Work → Bool} (steady : machine.Steady ends) :
    ∀ region known, Frugal (run machine region known)
  | .gives results, known => by
    unfold Ori.run
    exact Frugal.look known results
  | .plain work inputs outputs next, known => by
    unfold Ori.run
    refine Frugal.bind Frugal.spend fun _ => Frugal.bind (Frugal.look known inputs) fun given => ?_
    exact Frugal.bind (steady.frugal work given) fun helds => Frugal.run steady next _
  | .choice selector regions outputs next, known => by
    unfold Ori.run
    refine Frugal.bind Frugal.spend fun _ => Frugal.bind (Frugal.look known _) fun given => ?_
    refine Frugal.bind (Frugal.count machine given) fun taken => ?_
    exact Frugal.bind (Frugal.runNth steady regions taken known) fun helds => Frugal.run steady next _
  | .loop variables body next, known => by
    unfold Ori.run
    refine Frugal.bind Frugal.spend fun _ => Frugal.bind (Frugal.look known _) fun start => ?_
    refine Frugal.bind (fun steps => ?_) fun helds => Frugal.run steady next _
    exact Frugal.rounds (fun helds => Frugal.run steady body _) steps start steps

theorem Frugal.runNth {machine : Machine Work V End} {ends : Work → Bool} (steady : machine.Steady ends) :
    ∀ regions taken known, Frugal (runNth machine regions taken known)
  | [], _, _ => by
    unfold Ori.runNth
    exact Frugal.stop _
  | region :: _, 0, known => by
    unfold Ori.runNth
    exact Frugal.run steady region known
  | _ :: others, at_ + 1, known => by
    unfold Ori.runNth
    exact Frugal.runNth steady others at_ known

end

mutual

/-- Whether nothing in a region can end the program. -/
def quiet (ends : Work → Bool) : Region Work → Bool
  | .gives _ => true
  | .plain work _ _ next => !ends work && quiet ends next
  | .choice _ regions _ next => quietAll ends regions && quiet ends next
  | .loop _ body next => quiet ends body && quiet ends next

def quietAll (ends : Work → Bool) : List (Region Work) → Bool
  | [] => true
  | region :: others => quiet ends region && quietAll ends others

end

mutual

theorem Silent.run {machine : Machine Work V End} {ends : Work → Bool} (steady : machine.Steady ends) :
    ∀ region known, quiet ends region = true → Silent (run machine region known)
  | .gives results, known, _ => by
    unfold Ori.run
    exact Silent.look known results
  | .plain work inputs outputs next, known, is_quiet => by
    simp only [quiet, Bool.and_eq_true, Bool.not_eq_true'] at is_quiet
    unfold Ori.run
    refine Silent.bind Silent.spend fun _ => Silent.bind (Silent.look known inputs) fun given => ?_
    exact Silent.bind (steady.silent work given is_quiet.1) fun helds => Silent.run steady next _ is_quiet.2
  | .choice selector regions outputs next, known, is_quiet => by
    simp only [quiet, Bool.and_eq_true] at is_quiet
    unfold Ori.run
    refine Silent.bind Silent.spend fun _ => Silent.bind (Silent.look known _) fun given => ?_
    refine Silent.bind (Silent.count machine given) fun taken => ?_
    exact Silent.bind (Silent.runNth steady regions taken known is_quiet.1) fun helds => Silent.run steady next _ is_quiet.2
  | .loop variables body next, known, is_quiet => by
    simp only [quiet, Bool.and_eq_true] at is_quiet
    unfold Ori.run
    refine Silent.bind Silent.spend fun _ => Silent.bind (Silent.look known _) fun start => ?_
    refine Silent.bind (fun steps => ?_) fun helds => Silent.run steady next _ is_quiet.2
    exact Silent.rounds (fun helds => Silent.run steady body _ is_quiet.1) steps start steps

theorem Silent.runNth {machine : Machine Work V End} {ends : Work → Bool} (steady : machine.Steady ends) :
    ∀ regions taken known, quietAll ends regions = true → Silent (runNth machine regions taken known)
  | [], _, _, _ => by
    unfold Ori.runNth
    exact Silent.stop (by simp)
  | region :: _, 0, known, is_quiet => by
    simp only [quietAll, Bool.and_eq_true] at is_quiet
    unfold Ori.runNth
    exact Silent.run steady region known is_quiet.1
  | _ :: others, at_ + 1, known, is_quiet => by
    simp only [quietAll, Bool.and_eq_true] at is_quiet
    unfold Ori.runNth
    exact Silent.runNth steady others at_ known is_quiet.2

end

end Ori
