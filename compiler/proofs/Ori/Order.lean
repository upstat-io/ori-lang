import Ori.Machine

/-!
# What passes the check is made before it is used

The compiler checks a graph by giving every node a place in one line: a node, then what its regions hold, one region after
another, and then the next node of its own region. At the end of each region is a place where its results are read. A value
can be used from behind what makes it to the end of the region that it was made in. This file says that this is enough:
whoever runs a graph that passes never reads a value that has not been made, whichever way it takes.

What is modelled: the places, from where to where a value can be used, and the check of every use. Also that a node has no
more outputs than its operation or its regions give, which the compiler checks by comparing their types.

What is not: how the Rust code finds the places, which is region by region, in the order of the columns. The numbers are
the same, which the comparison with the Rust code shows. The other rules that the compiler checks are about types.
-/

namespace Ori

variable {Work V End : Type}

/-- A place where a value is used. -/
structure Use where
  place : Nat
  value : Value
  deriving Repr

/-- From where to where a value can be used. -/
structure Reach where
  value : Value
  first : Nat
  last : Nat
  deriving Repr

mutual

/-- How many places the rest of a region takes. The last one is that of its results.

@contract order.size specifies -/
def size : Region Work → Nat
  | .gives _ => 1
  | .plain _ _ _ next => 1 + size next
  | .choice _ regions _ next => 1 + sizeOfAll regions + size next
  | .loop _ body next => 1 + size body + size next

def sizeOfAll : List (Region Work) → Nat
  | [] => 0
  | region :: others => size region + sizeOfAll others

end

mutual

/-- All that is used in the rest of a region, which begins at `place`. -/
def uses : Region Work → (place : Nat) → List Use
  | .gives results, place => results.map (⟨place, ·⟩)
  | .plain _ inputs _ next, place => inputs.map (⟨place, ·⟩) ++ uses next (place + 1)
  | .choice selector regions _ next, place =>
    ⟨place, selector⟩ :: usesOfAll regions (place + 1) ++ uses next (place + 1 + sizeOfAll regions)
  | .loop variables body next, place =>
    variables.map (⟨place, ·.input⟩) ++ uses body (place + 1) ++ uses next (place + 1 + size body)

def usesOfAll : List (Region Work) → (place : Nat) → List Use
  | [], _ => []
  | region :: others, place => uses region place ++ usesOfAll others (place + size region)

end

mutual

/-- Where all that is made in the rest of a region can be used: an output from the first place behind its node to the end of
the region, and an argument in the whole region that it belongs to.

@contract order.reaches specifies -/
def reaches : Region Work → (place : Nat) → List Reach
  | .gives _, _ => []
  | .plain _ _ outputs next, place =>
    outputs.map (⟨·, place + 1, place + size next⟩) ++ reaches next (place + 1)
  | .choice _ regions outputs next, place =>
    let behind := place + 1 + sizeOfAll regions
    reachesOfAll regions (place + 1) ++ outputs.map (⟨·, behind, behind + size next - 1⟩) ++ reaches next behind
  | .loop variables body next, place =>
    let behind := place + 1 + size body
    variables.map (⟨·.argument, place + 1, behind - 1⟩) ++ reaches body (place + 1)
      ++ variables.map (⟨·.output, behind, behind + size next - 1⟩) ++ reaches next behind

def reachesOfAll : List (Region Work) → (place : Nat) → List Reach
  | [], _ => []
  | region :: others, place => reaches region place ++ reachesOfAll others (place + size region)

end

/-- Where all that a function has can be used. What it takes can be used everywhere. -/
def Function.reaches (function : Function Work) : List Reach :=
  (function.context ++ function.parameters).map (⟨·, 0, size function.body - 1⟩) ++ Ori.reaches function.body 0

/-- Whether a value can be used at a place.

@contract order.can_see specifies -/
def canSee (reaches : List Reach) (use : Use) : Bool :=
  reaches.any fun reach => reach.value == use.value && reach.first ≤ use.place && use.place ≤ reach.last

/-- Whether everything that a function uses can be used where it is.

@contract check.in_order specifies -/
def Function.isInOrder (function : Function Work) : Bool :=
  (uses function.body 0).all (canSee function.reaches)

/-! ## The same without places -/

mutual

/-- Whether everything that the rest of a region uses has been made before, if `seen` has. -/
def Scoped : (seen : Value → Prop) → Region Work → Prop
  | seen, .gives results => ∀ value ∈ results, seen value
  | seen, .plain _ inputs outputs next =>
    (∀ value ∈ inputs, seen value) ∧ Scoped (fun value => value ∈ outputs ∨ seen value) next
  | seen, .choice selector regions outputs next =>
    seen selector ∧ ScopedAll seen regions ∧ Scoped (fun value => value ∈ outputs ∨ seen value) next
  | seen, .loop variables body next =>
    (∀ value ∈ variables.map (·.input), seen value)
      ∧ Scoped (fun value => value ∈ variables.map (·.argument) ∨ seen value) body
      ∧ Scoped (fun value => value ∈ variables.map (·.output) ∨ seen value) next

def ScopedAll : (seen : Value → Prop) → List (Region Work) → Prop
  | _, [] => True
  | seen, region :: others => Scoped seen region ∧ ScopedAll seen others

end

/-- @contract order.size proves -/
theorem size_positive : ∀ region : Region Work, 0 < size region
  | .gives _ => by simp [size]
  | .plain .. => by simp only [size]; omega
  | .choice .. => by simp only [size]; omega
  | .loop .. => by simp only [size]; omega

mutual

/-- What is made in the rest of a region can be used nowhere else.

@contract order.reaches proves -/
theorem reaches_within : ∀ (region : Region Work) (place : Nat), ∀ reach ∈ reaches region place,
    place < reach.first ∧ reach.last < place + size region
  | .gives _, _, reach, found => by simp [reaches] at found
  | .plain _ _ outputs next, place, reach, found => by
    simp only [reaches, List.mem_append, List.mem_map] at found
    simp only [size]
    rcases found with ⟨value, _, rfl⟩ | found
    · constructor <;> simp only <;> omega
    · have inside := reaches_within next (place + 1) reach found
      omega
  | .choice _ regions outputs next, place, reach, found => by
    simp only [reaches, List.mem_append, List.mem_map] at found
    simp only [size]
    have more := size_positive next
    rcases found with (found | ⟨value, _, rfl⟩) | found
    · have inside := reachesOfAll_within regions (place + 1) reach found
      omega
    · constructor <;> simp only <;> omega
    · have inside := reaches_within next _ reach found
      omega
  | .loop variables body next, place, reach, found => by
    simp only [reaches, List.mem_append, List.mem_map] at found
    simp only [size]
    have more := size_positive next
    have some_ := size_positive body
    rcases found with ((⟨each, _, rfl⟩ | found) | ⟨each, _, rfl⟩) | found
    · constructor <;> simp only <;> omega
    · have inside := reaches_within body (place + 1) reach found
      omega
    · constructor <;> simp only <;> omega
    · have inside := reaches_within next _ reach found
      omega

theorem reachesOfAll_within : ∀ (regions : List (Region Work)) (place : Nat), ∀ reach ∈ reachesOfAll regions place,
    place < reach.first ∧ reach.last < place + sizeOfAll regions
  | [], _, reach, found => by simp [reachesOfAll] at found
  | region :: others, place, reach, found => by
    simp only [reachesOfAll, List.mem_append] at found
    simp only [sizeOfAll]
    rcases found with found | found
    · have inside := reaches_within region place reach found
      omega
    · have inside := reachesOfAll_within others (place + size region) reach found
      omega

end

/-- Whether every use of some code can be used where it is. -/
def Allowed (reaches : List Reach) (uses : List Use) : Prop :=
  ∀ use ∈ uses, ∃ reach ∈ reaches, reach.value = use.value ∧ reach.first ≤ use.place ∧ use.place ≤ reach.last

/-- Whether everything that reaches from outside into the places from `first` to before `behind` has been seen. What has
been made before and lies around them reaches all of these places, and anything else none of them. -/
def Around (seen : Value → Prop) (outer : List Reach) (first behind : Nat) : Prop :=
  ∀ reach ∈ outer, seen reach.value ∨ reach.last < first ∨ behind ≤ reach.first

theorem Around.more {seen seen' : Value → Prop} {outer added : List Reach} {first behind first' behind' : Nat}
    (around : Around seen outer first behind) (grows : ∀ value, seen value → seen' value) (starts : first ≤ first')
    (ends : behind' ≤ behind) (new : Around seen' added first' behind') : Around seen' (outer ++ added) first' behind' := by
  intro reach found
  rcases List.mem_append.mp found with found | found
  · rcases around reach found with is_seen | before | after
    · exact .inl (grows _ is_seen)
    · exact .inr (.inl (by omega))
    · exact .inr (.inr (by omega))
  · exact new reach found

/-- What is used at the first of these places has been seen. -/
theorem Around.sees {seen : Value → Prop} {outer inner : List Reach} {uses : List Use} {place behind : Nat}
    (around : Around seen outer place behind) (inside : place < behind) (later : ∀ reach ∈ inner, place < reach.first)
    (allowed : Allowed (outer ++ inner) uses) : ∀ use ∈ uses, use.place = place → seen use.value := by
  intro use found here
  obtain ⟨reach, found, same, first, last⟩ := allowed use found
  rcases List.mem_append.mp found with found | found
  · rcases around reach found with is_seen | before | after
    · rwa [← same]
    · omega
    · omega
  · have := later reach found
    omega

theorem Allowed.of_perm {reaches reaches' : List Reach} {uses uses' : List Use} (allowed : Allowed reaches uses)
    (same : ∀ reach ∈ reaches, reach ∈ reaches') (part : ∀ use ∈ uses', use ∈ uses) : Allowed reaches' uses' := by
  intro use found
  obtain ⟨reach, found, rest⟩ := allowed use (part use found)
  exact ⟨reach, same reach found, rest⟩

mutual

/-- The places say it all: where every use is allowed, everything has been made before it is used. `outer` is what is made
outside of this part of a region.

@contract order.reaches proves -/
theorem scoped_of_allowed : ∀ (region : Region Work) (place : Nat) (seen : Value → Prop) (outer : List Reach),
    Around seen outer place (place + size region) → Allowed (outer ++ reaches region place) (uses region place) →
    Scoped seen region
  | .gives results, place, seen, outer, around, allowed => by
    intro value found
    exact around.sees (by simp [size]) (by simp [reaches]) allowed ⟨place, value⟩ (by simp [uses, found]) rfl
  | .plain work inputs outputs next, place, seen, outer, around, allowed => by
    have later : ∀ reach ∈ reaches (.plain work inputs outputs next) place, place < reach.first := fun reach found =>
      (reaches_within _ place reach found).1
    refine ⟨fun value found => ?_, ?_⟩
    · exact around.sees (by simp only [size]; omega) later allowed ⟨place, value⟩ (by simp [uses, found]) rfl
    · refine scoped_of_allowed next (place + 1) _ (outer ++ outputs.map (⟨·, place + 1, place + size next⟩)) ?_ ?_
      · refine around.more (fun _ is_seen => .inr is_seen) (by omega) (by simp only [size]; omega) fun reach found => ?_
        obtain ⟨value, made, rfl⟩ := List.mem_map.mp found
        exact .inl (.inl made)
      · refine allowed.of_perm (fun reach found => ?_) fun use found => ?_
        · simpa [reaches, List.append_assoc] using found
        · simp [uses, found]
  | .choice selector regions outputs next, place, seen, outer, around, allowed => by
    have later : ∀ reach ∈ reaches (.choice selector regions outputs next) place, place < reach.first :=
      fun reach found => (reaches_within _ place reach found).1
    refine ⟨?_, ?_, ?_⟩
    · exact around.sees (by simp only [size]; omega) later allowed ⟨place, selector⟩ (by simp [uses]) rfl
    · refine scopedAll_of_allowed regions (place + 1) seen (outer ++
        (outputs.map (⟨·, place + 1 + sizeOfAll regions, place + 1 + sizeOfAll regions + size next - 1⟩)
          ++ reaches next (place + 1 + sizeOfAll regions))) ?_ ?_
      · refine around.more (fun _ is_seen => is_seen) (by omega) (by simp only [size]; omega) fun reach found => ?_
        rcases List.mem_append.mp found with found | found
        · obtain ⟨value, _, rfl⟩ := List.mem_map.mp found
          exact .inr (.inr (Nat.le_refl _))
        · have inside := reaches_within next _ reach found
          exact .inr (.inr (by omega))
      · refine allowed.of_perm (fun reach found => ?_) fun use found => ?_
        · simp only [reaches, List.mem_append] at found ⊢
          rcases found with found | (found | found) | found
          · exact .inl (.inl found)
          · exact .inr found
          · exact .inl (.inr (.inl found))
          · exact .inl (.inr (.inr found))
        · simp [uses, found]
    · refine scoped_of_allowed next (place + 1 + sizeOfAll regions) _ (outer ++ (reachesOfAll regions (place + 1)
        ++ outputs.map (⟨·, place + 1 + sizeOfAll regions, place + 1 + sizeOfAll regions + size next - 1⟩))) ?_ ?_
      · refine around.more (fun _ is_seen => .inr is_seen) (by omega) (by simp only [size]; omega) fun reach found => ?_
        rcases List.mem_append.mp found with found | found
        · have inside := reachesOfAll_within regions _ reach found
          exact .inr (.inl (by omega))
        · obtain ⟨value, given, rfl⟩ := List.mem_map.mp found
          exact .inl (.inl given)
      · refine allowed.of_perm (fun reach found => ?_) fun use found => ?_
        · simpa [reaches, List.append_assoc] using found
        · simp [uses, found]
  | .loop variables body next, place, seen, outer, around, allowed => by
    have later : ∀ reach ∈ reaches (.loop variables body next) place, place < reach.first :=
      fun reach found => (reaches_within _ place reach found).1
    have more := size_positive body
    refine ⟨fun value found => ?_, ?_, ?_⟩
    · obtain ⟨each, one, rfl⟩ := List.mem_map.mp found
      exact around.sees (by simp only [size]; omega) later allowed ⟨place, each.input⟩
        (by simp only [uses, List.mem_append, List.mem_map]; exact .inl (.inl ⟨each, one, rfl⟩)) rfl
    · refine scoped_of_allowed body (place + 1) _ (outer ++
        (variables.map (⟨·.argument, place + 1, place + 1 + size body - 1⟩)
          ++ (variables.map (⟨·.output, place + 1 + size body, place + 1 + size body + size next - 1⟩)
            ++ reaches next (place + 1 + size body)))) ?_ ?_
      · refine around.more (fun _ is_seen => .inr is_seen) (by omega) (by simp only [size]; omega) fun reach found => ?_
        rcases List.mem_append.mp found with found | found
        · obtain ⟨each, one, rfl⟩ := List.mem_map.mp found
          exact .inl (.inl (List.mem_map.mpr ⟨each, one, rfl⟩))
        · rcases List.mem_append.mp found with found | found
          · obtain ⟨each, _, rfl⟩ := List.mem_map.mp found
            exact .inr (.inr (Nat.le_refl _))
          · have inside := reaches_within next _ reach found
            exact .inr (.inr (by omega))
      · refine allowed.of_perm (fun reach found => ?_) fun use found => ?_
        · simp only [reaches, List.mem_append] at found ⊢
          rcases found with found | ((found | found) | found) | found
          · exact .inl (.inl found)
          · exact .inl (.inr (.inl found))
          · exact .inr found
          · exact .inl (.inr (.inr (.inl found)))
          · exact .inl (.inr (.inr (.inr found)))
        · simp [uses, found]
    · refine scoped_of_allowed next (place + 1 + size body) _ (outer ++
        (variables.map (⟨·.argument, place + 1, place + 1 + size body - 1⟩) ++ reaches body (place + 1)
          ++ variables.map (⟨·.output, place + 1 + size body, place + 1 + size body + size next - 1⟩))) ?_ ?_
      · refine around.more (fun _ is_seen => .inr is_seen) (by omega) (by simp only [size]; omega) fun reach found => ?_
        rcases List.mem_append.mp found with found | found
        · rcases List.mem_append.mp found with found | found
          · obtain ⟨each, _, rfl⟩ := List.mem_map.mp found
            exact .inr (.inl (by simp only; omega))
          · have inside := reaches_within body _ reach found
            exact .inr (.inl (by omega))
        · obtain ⟨each, one, rfl⟩ := List.mem_map.mp found
          exact .inl (.inl (List.mem_map.mpr ⟨each, one, rfl⟩))
      · refine allowed.of_perm (fun reach found => ?_) fun use found => ?_
        · simpa [reaches, List.append_assoc] using found
        · simp [uses, found]

theorem scopedAll_of_allowed : ∀ (regions : List (Region Work)) (place : Nat) (seen : Value → Prop) (outer : List Reach),
    Around seen outer place (place + sizeOfAll regions) →
    Allowed (outer ++ reachesOfAll regions place) (usesOfAll regions place) → ScopedAll seen regions
  | [], _, _, _, _, _ => trivial
  | region :: others, place, seen, outer, around, allowed => by
    refine ⟨?_, ?_⟩
    · refine scoped_of_allowed region place seen (outer ++ reachesOfAll others (place + size region)) ?_ ?_
      · refine around.more (fun _ is_seen => is_seen) (by omega) (by simp only [sizeOfAll]; omega) fun reach found => ?_
        have inside := reachesOfAll_within others _ reach found
        exact .inr (.inr (by omega))
      · refine allowed.of_perm (fun reach found => ?_) fun use found => ?_
        · simp only [reachesOfAll, List.mem_append] at found ⊢
          rcases found with found | found | found
          · exact .inl (.inl found)
          · exact .inr found
          · exact .inl (.inr found)
        · simp [usesOfAll, found]
    · refine scopedAll_of_allowed others (place + size region) seen (outer ++ reaches region place) ?_ ?_
      · refine around.more (fun _ is_seen => is_seen) (by omega) (by simp only [sizeOfAll]; omega) fun reach found => ?_
        have inside := reaches_within region _ reach found
        exact .inr (.inl (by omega))
      · refine allowed.of_perm (fun reach found => ?_) fun use found => ?_
        · simpa [reachesOfAll, List.append_assoc] using found
        · simp [usesOfAll, found]

end

/-! ## Nothing is missing -/

/-- How many results a region gives. -/
def resultCount : Region Work → Nat
  | .gives results => results.length
  | .plain _ _ _ next | .choice _ _ _ next | .loop _ _ next => resultCount next

mutual

/-- Whether every node gets as much for its outputs as it has of them. `gives` says how much an operation gives.

@contract check.shape specifies -/
def isShaped (gives : Work → Nat) : Region Work → Bool
  | .gives _ => true
  | .plain work _ outputs next => outputs.length ≤ gives work && isShaped gives next
  | .choice _ regions outputs next => areShaped gives outputs.length regions && isShaped gives next
  | .loop variables body next =>
    resultCount body == variables.length + 1 && isShaped gives body && isShaped gives next

def areShaped (gives : Work → Nat) (count : Nat) : List (Region Work) → Bool
  | [] => true
  | region :: others => resultCount region == count && isShaped gives region && areShaped gives count others

end

/-- Whether a part of a run never finds that something is missing. -/
def Complete (part : Run End α) : Prop :=
  ∀ steps value, part steps ≠ .error (.missing value)

/-- Whether whatever a part of a run gives holds for `fact`. -/
def Gives (part : Run End α) (fact : α → Prop) : Prop :=
  ∀ steps result left, part steps = .ok (result, left) → fact result

theorem Complete.pure (result : α) : Complete (End := End) (pure result) := by
  intro _ _ same
  cases same

theorem Complete.stop {trouble : Trouble End} (other : ∀ value, trouble ≠ .missing value) :
    Complete (α := α) (stop trouble) := by
  intro _ value same
  cases same
  exact other value rfl

theorem Complete.spend : Complete (End := End) spend := by
  intro steps _ same
  cases steps <;> cases same

theorem Complete.bind {first : Run End α} {others : α → Run End β} {fact : α → Prop} (start : Complete first)
    (gives : Gives first fact) (goesOn : ∀ result, fact result → Complete (others result)) :
    Complete (first >>= others) := by
  intro steps value same
  have opened : (first >>= others) steps = match first steps with
    | .ok (result, left) => others result left
    | .error trouble => .error trouble := rfl
  rw [opened] at same
  match done : first steps with
  | .ok (between, rest) =>
    rw [done] at same
    exact goesOn between (gives steps between rest done) rest value same
  | .error trouble =>
    rw [done] at same
    cases same
    exact start steps value done

theorem Gives.anything (part : Run End α) : Gives part fun _ => True :=
  fun _ _ _ _ => trivial

theorem Gives.bind {first : Run End α} {others : α → Run End β} {fact : α → Prop} {fact' : β → Prop}
    (gives : Gives first fact) (goesOn : ∀ result, fact result → Gives (others result) fact') :
    Gives (first >>= others) fact' := by
  intro steps result left same
  have opened : (first >>= others) steps = match first steps with
    | .ok (result, left) => others result left
    | .error trouble => .error trouble := rfl
  rw [opened] at same
  match done : first steps with
  | .ok (between, rest) =>
    rw [done] at same
    exact goesOn between (gives steps between rest done) rest result left same
  | .error _ =>
    rw [done] at same
    cases same

theorem Gives.pure {result : α} {fact : α → Prop} (is_so : fact result) : Gives (End := End) (pure result) fact := by
  intro _ _ _ same
  cases same
  exact is_so

theorem Gives.stop {trouble : Trouble End} {fact : α → Prop} : Gives (stop trouble) fact := by
  intro _ _ _ same
  cases same

theorem look_complete {known : Known V} : ∀ {values : List Value}, (∀ value ∈ values, known value ≠ none) →
    Complete (End := End) (look known values)
  | [], _ => Complete.pure _
  | value :: others, there => by
    unfold look
    split
    case _ missing => exact absurd missing (there value (List.mem_cons_self ..))
    case _ =>
      exact Complete.bind (look_complete fun one found => there one (List.mem_cons_of_mem _ found)) (Gives.anything _)
        fun _ _ => Complete.pure _

theorem look_gives (known : Known V) : ∀ values : List Value,
    Gives (End := End) (look known values) (·.length = values.length)
  | [] => Gives.pure rfl
  | value :: others => by
    unfold look
    split
    · exact Gives.stop
    · exact Gives.bind (look_gives known others) fun _ same => Gives.pure (by simp [same])

/-- What gets something is known afterwards, and what was known stays so.

@contract run.pass proves -/
theorem learn_complete : ∀ (values : List Value) (helds : List (Held V)) (known : Known V), values.length ≤ helds.length →
    ∀ value, (value ∈ values ∨ known value ≠ none) → learn known values helds value ≠ none
  | [], _, _, _, value, there => by
    simpa [learn] using there
  | first :: values, held :: helds, known, enough, value, there => by
    refine learn_complete values helds _ (by simpa using enough) value ?_
    rcases there with found | is_known
    · rcases List.mem_cons.mp found with rfl | found
      · exact .inr (by simp)
      · exact .inl found
    · refine .inr ?_
      split
      · simp
      · exact is_known

theorem count_complete (machine : Machine Work V End) (helds : List (Held V)) : Complete (machine.count helds) := by
  unfold Machine.count
  split
  · split
    · exact Complete.pure _
    · exact Complete.stop (by simp)
  · exact Complete.stop (by simp)

theorem rounds_complete {machine : Machine Work V End} {once : List (Held V) → Run End (List (Held V))} {count : Nat}
    (complete : ∀ helds, helds.length = count → Complete (once helds))
    (gives : ∀ helds, Gives (once helds) (·.length = count + 1)) :
    ∀ most helds, helds.length = count → Complete (rounds machine once most helds)
  | 0, _, _ => Complete.stop (by simp)
  | most + 1, helds, enough => by
    unfold rounds
    refine Complete.bind Complete.spend (Gives.anything _) fun _ _ => ?_
    refine Complete.bind (complete helds enough) (gives helds) fun results same => ?_
    refine Complete.bind (count_complete machine results) (Gives.anything _) fun number _ => ?_
    split
    · exact Complete.pure _
    · exact rounds_complete complete gives most _ (by simp [same])

theorem rounds_gives {machine : Machine Work V End} {once : List (Held V) → Run End (List (Held V))} {count : Nat}
    (gives : ∀ helds, Gives (once helds) (·.length = count + 1)) :
    ∀ most helds, Gives (rounds machine once most helds) (·.length = count)
  | 0, _ => Gives.stop
  | most + 1, helds => by
    unfold rounds
    refine Gives.bind (Gives.anything _) fun _ _ => Gives.bind (gives helds) fun results same => ?_
    refine Gives.bind (Gives.anything _) fun number _ => ?_
    split
    · exact Gives.pure (by simp [same])
    · exact rounds_gives gives most _

/-- A region gives as much as it has results. -/
theorem run_gives (machine : Machine Work V End) : ∀ (region : Region Work) (known : Known V),
    Gives (run machine region known) (·.length = resultCount region)
  | .gives results, known => by
    unfold run
    exact look_gives known results
  | .plain work inputs outputs next, known => by
    unfold run
    refine Gives.bind (Gives.anything _) fun _ _ => Gives.bind (Gives.anything _) fun _ _ => ?_
    exact Gives.bind (Gives.anything _) fun _ _ => run_gives machine next _
  | .choice selector regions outputs next, known => by
    unfold run
    refine Gives.bind (Gives.anything _) fun _ _ => Gives.bind (Gives.anything _) fun _ _ => ?_
    refine Gives.bind (Gives.anything _) fun _ _ => ?_
    exact Gives.bind (Gives.anything _) fun _ _ => run_gives machine next _
  | .loop variables body next, known => by
    unfold run
    refine Gives.bind (Gives.anything _) fun _ _ => Gives.bind (Gives.anything _) fun _ _ => ?_
    exact Gives.bind (Gives.anything _) fun _ _ => run_gives machine next _

theorem runNth_gives (machine : Machine Work V End) {gives : Work → Nat} {count : Nat} :
    ∀ (regions : List (Region Work)) (taken : Nat) (known : Known V), areShaped gives count regions = true →
      Gives (runNth machine regions taken known) (·.length = count)
  | [], _, _, _ => by
    unfold runNth
    exact Gives.stop
  | region :: _, 0, known, shaped => by
    simp only [areShaped, Bool.and_eq_true, beq_iff_eq] at shaped
    unfold runNth
    rw [← shaped.1.1]
    exact run_gives machine region known
  | _ :: others, taken + 1, known, shaped => by
    simp only [areShaped, Bool.and_eq_true, beq_iff_eq] at shaped
    unfold runNth
    exact runNth_gives machine others taken known shaped.2

/-- What is asked of a machine: that its operations miss nothing, and that each gives as much as `gives` says. -/
structure Machine.Sound (machine : Machine Work V End) (gives : Work → Nat) : Prop where
  complete : ∀ work given, Complete (machine.work work given)
  enough : ∀ work given, Gives (machine.work work given) (gives work ≤ ·.length)

mutual

/-- @contract run.region proves -/
theorem run_complete {machine : Machine Work V End} {gives : Work → Nat} (sound : machine.Sound gives) :
    ∀ (region : Region Work) (seen : Value → Prop) (known : Known V), Scoped seen region → isShaped gives region = true →
      (∀ value, seen value → known value ≠ none) → Complete (run machine region known)
  | .gives results, seen, known, visible, _, there => by
    unfold run
    exact look_complete fun value found => there value (visible value found)
  | .plain work inputs outputs next, seen, known, visible, shaped, there => by
    simp only [isShaped, Bool.and_eq_true, decide_eq_true_eq] at shaped
    unfold run
    refine Complete.bind Complete.spend (Gives.anything _) fun _ _ => ?_
    refine Complete.bind (look_complete fun value found => there value (visible.1 value found)) (Gives.anything _) fun given _ => ?_
    refine Complete.bind (sound.complete work given) (sound.enough work given) fun helds enough => ?_
    refine run_complete sound next _ _ visible.2 shaped.2 fun value is_seen => ?_
    exact learn_complete outputs helds known (Nat.le_trans shaped.1 enough) value (is_seen.imp id (there value))
  | .choice selector regions outputs next, seen, known, visible, shaped, there => by
    simp only [isShaped, Bool.and_eq_true] at shaped
    unfold run
    refine Complete.bind Complete.spend (Gives.anything _) fun _ _ => ?_
    refine Complete.bind (look_complete fun value found => ?_) (Gives.anything _) fun given _ => ?_
    · rw [List.mem_singleton.mp found]
      exact there selector visible.1
    refine Complete.bind (count_complete machine given) (Gives.anything _) fun taken _ => ?_
    refine Complete.bind (runNth_complete sound regions taken seen known visible.2.1 shaped.1 there)
      (runNth_gives machine regions taken known shaped.1) fun helds same => ?_
    refine run_complete sound next _ _ visible.2.2 shaped.2 fun value is_seen => ?_
    exact learn_complete outputs helds known (Nat.le_of_eq same.symm) value (is_seen.imp id (there value))
  | .loop variables body next, seen, known, visible, shaped, there => by
    simp only [isShaped, Bool.and_eq_true, beq_iff_eq] at shaped
    unfold run
    have gives_more : ∀ helds : List (Held V), Gives (run machine body (learn known (variables.map (·.argument)) helds))
        (·.length = variables.length + 1) := fun helds => by
      rw [← shaped.1.1]
      exact run_gives machine body _
    refine Complete.bind Complete.spend (Gives.anything _) fun _ _ => ?_
    refine Complete.bind (look_complete fun value found => there value (visible.1 value found)) (look_gives known _) fun start same => ?_
    refine Complete.bind (fact := (·.length = variables.length)) (fun steps => ?_) (fun steps => ?_) fun helds enough => ?_
    · refine rounds_complete (count := variables.length) (fun helds enough => ?_) gives_more steps start (by simpa using same) steps
      refine run_complete sound body _ _ visible.2.1 shaped.1.2 fun value is_seen => ?_
      exact learn_complete _ helds known (by simp [enough]) value (is_seen.imp id (there value))
    · exact rounds_gives gives_more steps start steps
    · refine run_complete sound next _ _ visible.2.2 shaped.2 fun value is_seen => ?_
      exact learn_complete _ helds known (by simp [enough]) value (is_seen.imp id (there value))

theorem runNth_complete {machine : Machine Work V End} {gives : Work → Nat} (sound : machine.Sound gives) {count : Nat} :
    ∀ (regions : List (Region Work)) (taken : Nat) (seen : Value → Prop) (known : Known V), ScopedAll seen regions →
      areShaped gives count regions = true → (∀ value, seen value → known value ≠ none) →
      Complete (runNth machine regions taken known)
  | [], _, _, _, _, _, _ => by
    unfold runNth
    exact Complete.stop (by simp)
  | region :: _, 0, seen, known, visible, shaped, there => by
    simp only [areShaped, Bool.and_eq_true] at shaped
    unfold runNth
    exact run_complete sound region seen known visible.1 shaped.1.2 there
  | _ :: others, taken + 1, seen, known, visible, shaped, there => by
    simp only [areShaped, Bool.and_eq_true] at shaped
    unfold runNth
    exact runNth_complete sound others taken seen known visible.2 shaped.2 there

end

/-! ## The fact that the compiler relies on -/

/-- A function that passes the check never uses a value that has not been made, whichever way it takes and however often it
goes round.

@contract run.trouble proves
@contract order.can_see proves
@contract check.in_order proves
@contract check.shape proves -/
theorem Function.nothing_missing {machine : Machine Work V End} {gives : Work → Nat} (sound : machine.Sound gives)
    (function : Function Work) (in_order : function.isInOrder = true) (shaped : isShaped gives function.body = true)
    (referred : Held V) (given : List (Held V)) : Complete (function.run machine referred given) := by
  have allowed : Allowed function.reaches (uses function.body 0) := by
    intro use found
    have seen := List.all_eq_true.mp in_order use found
    simpa [canSee, Bool.and_eq_true, and_assoc] using seen
  have visible : Scoped (· ∈ function.context ++ function.parameters) function.body := by
    refine scoped_of_allowed function.body 0 _ _ (fun reach found => ?_) allowed
    obtain ⟨value, taken, rfl⟩ := List.mem_map.mp found
    exact .inl taken
  refine run_complete sound function.body _ _ visible shaped fun value taken => ?_
  refine learn_complete function.parameters _ _ (by simp only [List.length_append, List.length_replicate]; omega) value ?_
  rcases List.mem_append.mp taken with taken | taken
  · exact .inr (learn_complete function.context _ _ (by simp) value (.inl taken))
  · exact .inl taken

end Ori
