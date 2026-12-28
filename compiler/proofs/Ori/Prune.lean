import Ori.Follows

/-!
# Removing what nobody uses keeps a function's meaning

The pass `prune` finds the values that the results depend on, and leaves out everything else: operations, whole choices and
loops, and single variables and outputs of those that stay.

What is modelled: which values need which others, the search for all that are needed, and what stays of the nodes, the
regions, their arguments, inputs, outputs and results.

What is not: that the rows which stay get new numbers, in their old order, and the tables beside the graph. The Rust code
looks at one needed value after another. Here all of them are looked at again until nothing new turns up, which finds
the same ones.
-/

namespace Ori

variable {Work V End α β : Type}

/-- Leaves out what is marked with `false`. What lies behind the last mark stays. -/
def keep : List Bool → List α → List α
  | [], entries => entries
  | _ :: _, [] => []
  | true :: marks, entry :: entries => entry :: keep marks entries
  | false :: marks, _ :: entries => keep marks entries

mutual

/-- What the live values of a region need. `given` marks the results of the region that somebody looks at.

@contract prune.needs specifies -/
def needs (live : Value → Bool) : List Bool → Region Work → List Value
  | given, .gives results => keep given results
  | given, .plain _ inputs outputs next =>
    (if outputs.any live then outputs ++ inputs else []) ++ needs live given next
  | given, .choice selector regions outputs next =>
    (if outputs.any live then selector :: needsOfAll live (outputs.map live) regions else []) ++ needs live given next
  | given, .loop variables body next =>
    let marks := variables.map fun each => live each.output || live each.argument
    let names := (keep marks variables).flatMap fun each => [each.input, each.argument, each.output]
    (if marks.any id then names ++ needs live (true :: marks) body else []) ++ needs live given next

def needsOfAll (live : Value → Bool) : List Bool → List (Region Work) → List Value
  | _, [] => []
  | given, region :: others => needs live given region ++ needsOfAll live given others

end

mutual

/-- What stays of a region.

@contract prune.region specifies -/
def prune (live : Value → Bool) : List Bool → Region Work → Region Work
  | given, .gives results => .gives (keep given results)
  | given, .plain work inputs outputs next =>
    if outputs.any live then .plain work inputs (outputs.filter live) (prune live given next) else prune live given next
  | given, .choice selector regions outputs next =>
    if outputs.any live then
      .choice selector (pruneAll live (outputs.map live) regions) (outputs.filter live) (prune live given next)
    else prune live given next
  | given, .loop variables body next =>
    if variables.any (live ·.output) then
      let marks := variables.map (live ·.output)
      .loop (variables.filter (live ·.output)) (prune live (true :: marks) body) (prune live given next)
    else prune live given next

def pruneAll (live : Value → Bool) : List Bool → List (Region Work) → List (Region Work)
  | _, [] => []
  | given, region :: others => prune live given region :: pruneAll live given others

end

/-! ## Agreeing on what is live -/

/-- Whether two runs know the same about everything that is live. -/
def Agree (live : Value → Bool) (known known' : Known V) : Prop :=
  ∀ value, live value = true → known value = known' value

theorem keep_map (name : β → α) : ∀ (marks : List Bool) (entries : List β),
    keep marks (entries.map name) = (keep marks entries).map name
  | [], _ => by simp [keep]
  | _ :: _, [] => by simp [keep]
  | true :: marks, _ :: entries => by simp [keep, keep_map name marks entries]
  | false :: marks, _ :: entries => by simp [keep, keep_map name marks entries]

theorem keep_marked (stays : β → Bool) : ∀ entries : List β, keep (entries.map stays) entries = entries.filter stays
  | [] => rfl
  | entry :: entries => by
    cases marked : stays entry <;> simp [keep, marked, keep_marked stays entries]

/-- Values that are the same for both runs hold the same, and the others may be left out. -/
theorem look_follows (known known' : Known V) (marks : List Bool) (values : List Value)
    (same : ∀ value ∈ keep marks values, known value = known' value) :
    Follows (End := End) (keep marks) (look known values) (look known' (keep marks values)) := by
  induction values generalizing marks with
  | nil => cases marks <;> exact Follows.pure (End := End) []
  | cons value values more =>
    have first (marks' : List Bool) (put : ∀ (γ : Type) (entry : γ) entries, keep marks (entry :: entries) = entry :: keep marks' entries) :
        Follows (End := End) (keep marks) (look known (value :: values)) (look known' (keep marks (value :: values))) := by
      rw [put] at same ⊢
      have others := more marks' fun v found => same v (List.mem_cons_of_mem _ found)
      simp only [look, ← same value (List.mem_cons_self ..)]
      cases known value with
      | none => exact Follows.stop _ (by simp)
      | some held =>
        refine Follows.bind others fun helds => ?_
        rw [← put]
        exact Follows.pure _
    match marks with
    | [] => exact first [] fun _ _ entries => by simp [keep]
    | true :: marks => exact first marks fun _ _ _ => rfl
    | false :: marks =>
      have others := more marks fun v found => same v found
      simp only [look, keep]
      cases known value with
      | none => exact Follows.stop _ (by simp)
      | some held => exact Follows.unseen others fun _ => rfl

theorem keep_all : ∀ (marked : List β) (entries : List α), keep (marked.map fun _ => true) entries = entries
  | [], _ => rfl
  | _ :: _, [] => rfl
  | _ :: marked, entry :: entries => congrArg (entry :: ·) (keep_all marked entries)

theorem look_same {known known' : Known V} {values : List Value} (same : ∀ value ∈ values, known value = known' value) :
    Follows (End := End) id (look known values) (look known' values) := by
  have followed := look_follows (End := End) known known' [] values (by simpa [keep] using same)
  rw [show (keep [] : List (Held V) → List (Held V)) = id from funext fun _ => by simp [keep]] at followed
  simpa only [keep] using followed

/-- Handing values on to what is live leaves two runs in agreement. `stays` says which of the entries are handed on in the
second run. -/
theorem learn_agrees {live : Value → Bool} (name : β → Value) (stays : β → Bool) :
    ∀ (entries : List β) (helds : List (Held V)) (known known' : Known V), Agree live known known' →
      (∀ entry ∈ entries, live (name entry) = true → stays entry = true) →
      Agree live (learn known (entries.map name) helds)
        (learn known' ((entries.filter stays).map name) (keep (entries.map stays) helds))
  | [], _, _, _, agree, _ => by simpa [learn] using agree
  | _ :: _, [], _, _, agree, _ => by
    simp only [List.map_cons, learn, keep]
    cases List.map name (List.filter stays _) <;> simpa [learn] using agree
  | entry :: entries, held :: helds, known, known', agree, dead => by
    have others := fun known known' (agree : Agree live known known') =>
      learn_agrees name stays entries helds known known' agree fun one found => dead one (List.mem_cons_of_mem _ found)
    cases marked : stays entry
    · simp only [List.map_cons, learn, keep, marked, List.filter_cons, Bool.false_eq_true, ite_false]
      refine others _ _ fun value is_live => ?_
      split
      case isTrue same =>
        subst same
        have stays := dead entry (List.mem_cons_self ..) is_live
        rw [marked] at stays
        cases stays
      case isFalse => exact agree value is_live
    · simp only [List.map_cons, learn, keep, marked, List.filter_cons, ite_true]
      refine others _ _ fun value is_live => ?_
      split
      · rfl
      · exact agree value is_live

/-- What is not live can change without anybody noticing. -/
theorem learn_dead {live : Value → Bool} {known known' : Known V} (agree : Agree live known known') {values : List Value}
    (dead : ¬ values.any live = true) (helds : List (Held V)) : Agree live (learn known values helds) known' := by
  have learned := learn_agrees (V := V) (live := live) id (fun _ => false) values helds known known' agree
    fun value found is_live => absurd (List.any_eq_true.mpr ⟨value, found, is_live⟩) dead
  have none_left : values.filter (fun _ => false) = [] := List.filter_eq_nil_iff.mpr fun _ _ => by simp
  rw [none_left] at learned
  simpa [learn] using learned

theorem count_follows {machine machine' : Machine Work V End} (replaces : machine'.Replaces machine) (marks : List Bool)
    (results : List (Held V)) :
    Follows id (machine.count results) (machine'.count (keep (true :: marks) results)) := by
  match results with
  | [] => exact Follows.stop _ (by simp)
  | none :: _ => exact Follows.stop _ (by simp)
  | some value :: _ =>
    simp only [Machine.count, keep, replaces.number]
    split
    · exact Follows.pure _
    · exact Follows.stop _ (by simp)

theorem rounds_follows {machine machine' : Machine Work V End} (replaces : machine'.Replaces machine) {marks : List Bool}
    {once once' : List (Held V) → Run End (List (Held V))}
    (same : ∀ helds, Follows (keep (true :: marks)) (once helds) (once' (keep marks helds))) :
    ∀ most most' helds, most ≤ most' →
      Follows (keep marks) (rounds machine once most helds) (rounds machine' once' most' (keep marks helds))
  | 0, _, _, _ => Follows.stop _ (by simp)
  | most + 1, most' + 1, helds, enough => by
    unfold rounds
    refine Follows.bind Follows.spend fun _ => Follows.bind (same helds) fun results => ?_
    refine Follows.bind (count_follows replaces marks results) fun number => ?_
    have next : (keep (true :: marks) results).tail = keep marks results.tail := by
      match results, marks with
      | [], [] | [], _ :: _ | _ :: _, _ => rfl
    rw [next]
    simp only [id]
    split
    · exact Follows.pure _
    · exact rounds_follows replaces same most most' _ (by omega)

mutual

/-- Whether everything that can end the program stays, because it has a live output, and so has every choice and loop
around it. Each such operation gives the state, and what a function gives in the end is made from that. -/
def endsStay (ends : Work → Bool) (live : Value → Bool) : Region Work → Bool
  | .gives _ => true
  | .plain work _ outputs next => (outputs.any live || !ends work) && endsStay ends live next
  | .choice _ regions outputs next =>
    (if outputs.any live then endsStayAll ends live regions else quietAll ends regions) && endsStay ends live next
  | .loop variables body next =>
    (if variables.any (live ·.output) then endsStay ends live body else quiet ends body) && endsStay ends live next

def endsStayAll (ends : Work → Bool) (live : Value → Bool) : List (Region Work) → Bool
  | [] => true
  | region :: others => endsStay ends live region && endsStayAll ends live others

end

/-- The marks of the variables that stay are the same whether they are taken from the arguments or from the outputs. -/
theorem marks_of_variables {live : Value → Bool} {variables : List Variable}
    (closed : ∀ each ∈ keep (variables.map fun each => live each.output || live each.argument) variables,
      live each.input = true ∧ live each.argument = true ∧ live each.output = true) :
    ∀ each ∈ variables, (live each.argument = true → live each.output = true)
      ∧ (live each.output = true → live each.input = true) := by
  rw [keep_marked fun each : Variable => live each.output || live each.argument] at closed
  intro each found
  constructor
  · intro is_live
    exact (closed each (List.mem_filter.mpr ⟨found, by simp [is_live]⟩)).2.2
  · intro is_live
    exact (closed each (List.mem_filter.mpr ⟨found, by simp [is_live]⟩)).1

mutual

/-- What stays of a region gives the results that somebody looks at, and ends the program where the region does.

@contract graph.region proves
@contract run.region proves
@contract prune.needs proves
@contract prune.region proves -/
theorem run_prune {machine machine' : Machine Work V End} {ends : Work → Bool} {live : Value → Bool}
    (steady : machine.Steady ends) (replaces : machine'.Replaces machine) :
    ∀ (region : Region Work) (given : List Bool) (known known' : Known V), Agree live known known' →
      (∀ value ∈ needs live given region, live value = true) → endsStay ends live region = true →
      Follows (keep given) (run machine region known) (run machine' (prune live given region) known')
  | .gives results, given, known, known', agree, closed, _ => by
    unfold prune run
    exact look_follows known known' given results fun value found => agree value (closed value (by simpa [needs] using found))
  | .plain work inputs outputs next, given, known, known', agree, closed, stay => by
    simp only [endsStay, Bool.and_eq_true, Bool.or_eq_true, Bool.not_eq_true'] at stay
    have others : ∀ value ∈ needs live given next, live value = true := fun value found => closed value (by simp [needs, found])
    by_cases used : outputs.any live = true
    · have here : ∀ value ∈ outputs ++ inputs, live value = true := fun value found =>
        closed value (by simp only [needs, used, ite_true, List.mem_append] at found ⊢; exact .inl found)
      have all : outputs.filter live = outputs := List.filter_eq_self.mpr fun value found => here value (by simp [found])
      simp only [prune, used, ite_true, run, all]
      refine Follows.bind Follows.spend fun _ => ?_
      refine Follows.bind (look_same fun value found => agree value (here value (by simp [found]))) fun helds => ?_
      refine Follows.bind (replaces.work work helds) fun results => ?_
      have learned := learn_agrees id (fun _ => true) outputs results known known' agree fun _ _ _ => rfl
      have all_left : outputs.filter (fun _ => true) = outputs := List.filter_eq_self.mpr fun _ _ => rfl
      simp only [List.map_id, all_left, keep_all] at learned
      exact run_prune steady replaces next given _ _ learned others stay.2
    · have is_silent : ends work = false := stay.1.resolve_left used
      simp only [prune, used, ite_false, run, Bool.false_eq_true]
      refine Follows.skip Frugal.spend Silent.spend fun _ => ?_
      refine Follows.skip (Frugal.look known inputs) (Silent.look known inputs) fun helds => ?_
      refine Follows.skip (steady.frugal work helds) (steady.silent work helds is_silent) fun results => ?_
      exact run_prune steady replaces next given _ _ (learn_dead agree used results) others stay.2
  | .choice selector regions outputs next, given, known, known', agree, closed, stay => by
    simp only [endsStay, Bool.and_eq_true] at stay
    have others : ∀ value ∈ needs live given next, live value = true := fun value found => closed value (by simp [needs, found])
    by_cases used : outputs.any live = true
    · simp only [used, ite_true] at stay
      have here : ∀ value ∈ selector :: needsOfAll live (outputs.map live) regions, live value = true := fun value found =>
        closed value (by simp only [needs, used, ite_true, List.mem_append]; exact .inl found)
      simp only [prune, used, ite_true, run]
      refine Follows.bind Follows.spend fun _ => ?_
      refine Follows.bind (look_same fun value found => agree value (here value (by simp at found; simp [found]))) fun helds => ?_
      have counted := count_follows replaces [] helds
      simp only [show keep [true] helds = helds by cases helds <;> simp [keep]] at counted
      refine Follows.bind counted fun taken => ?_
      refine Follows.bind (runNth_prune steady replaces regions taken (outputs.map live) known known' agree
        (fun value found => here value (List.mem_cons_of_mem _ found)) stay.1) fun results => ?_
      have learned := learn_agrees id live outputs results known known' agree fun _ _ is_live => is_live
      simp only [List.map_id] at learned
      exact run_prune steady replaces next given _ _ learned others stay.2
    · simp only [used, ite_false, Bool.false_eq_true] at stay
      simp only [prune, used, ite_false, run, Bool.false_eq_true]
      refine Follows.skip Frugal.spend Silent.spend fun _ => ?_
      refine Follows.skip (Frugal.look known _) (Silent.look known _) fun helds => ?_
      refine Follows.skip (Frugal.count machine helds) (Silent.count machine helds) fun taken => ?_
      refine Follows.skip (Frugal.runNth steady regions taken known) (Silent.runNth steady regions taken known stay.1)
        fun results => ?_
      exact run_prune steady replaces next given _ _ (learn_dead agree used results) others stay.2
  | .loop variables body next, given, known, known', agree, closed, stay => by
    simp only [endsStay, Bool.and_eq_true] at stay
    have others : ∀ value ∈ needs live given next, live value = true := fun value found => closed value (by simp [needs, found])
    by_cases used : variables.any (live ·.output) = true
    · simp only [used, ite_true] at stay
      obtain ⟨one, one_found, one_live⟩ := List.any_eq_true.mp used
      have marked : (variables.map fun each => live each.output || live each.argument).any id = true :=
        List.any_eq_true.mpr ⟨true, List.mem_map.mpr ⟨one, one_found, by simp [one_live]⟩, rfl⟩
      simp only [needs, marked, ite_true, List.mem_append] at closed
      have together := marks_of_variables (live := live) (variables := variables) fun each found =>
        ⟨closed _ (.inl (.inl (List.mem_flatMap.mpr ⟨each, found, by simp⟩))),
          closed _ (.inl (.inl (List.mem_flatMap.mpr ⟨each, found, by simp⟩))),
          closed _ (.inl (.inl (List.mem_flatMap.mpr ⟨each, found, by simp⟩)))⟩
      have same_marks : (variables.map fun each => live each.output || live each.argument) = variables.map (live ·.output) :=
        List.map_congr_left fun each found => by
          cases output : live each.output
          · cases argument : live each.argument
            · rfl
            · have := (together each found).1 argument
              rw [output] at this
              cases this
          · rfl
      rw [same_marks] at closed
      have inputs (name : Variable → Value) : keep (variables.map (live ·.output)) (variables.map name)
          = (variables.filter (live ·.output)).map name := by
        rw [keep_map, keep_marked]
      have starts := look_follows (End := End) known known' (variables.map (live ·.output)) (variables.map (·.input))
        (by
          rw [inputs]
          intro value found
          obtain ⟨each, stays, rfl⟩ := List.mem_map.mp found
          obtain ⟨found, is_live⟩ := List.mem_filter.mp stays
          exact agree _ ((together each found).2 is_live))
      rw [inputs] at starts
      simp only [prune, used, ite_true, run]
      refine Follows.bind Follows.spend fun _ => Follows.bind starts fun start => ?_
      have goes_round := rounds_follows replaces (marks := variables.map (live ·.output))
        (once := fun helds => run machine body (learn known (variables.map (·.argument)) helds))
        (once' := fun helds => run machine' (prune live (true :: variables.map (live ·.output)) body)
          (learn known' ((variables.filter (live ·.output)).map (·.argument)) helds))
        fun helds => run_prune steady replaces body (true :: variables.map (live ·.output)) _ _
          (learn_agrees (·.argument) (live ·.output) variables helds known known' agree
            fun each found is_live => (together each found).1 is_live)
          (fun value found => closed value (.inl (.inr found))) stay.1
      refine Follows.bind (kept := keep (variables.map (live ·.output)))
        (fun steps more enough => goes_round steps more start enough steps more enough) fun results => ?_
      exact run_prune steady replaces next given _ _
        (learn_agrees (·.output) (live ·.output) variables results known known' agree fun _ _ is_live => is_live) others stay.2
    · simp only [used, ite_false, Bool.false_eq_true] at stay
      simp only [prune, used, ite_false, run, Bool.false_eq_true]
      refine Follows.skip Frugal.spend Silent.spend fun _ => ?_
      refine Follows.skip (Frugal.look known _) (Silent.look known _) fun start => ?_
      refine Follows.skip (fun steps => Frugal.rounds (fun helds => Frugal.run steady body _) steps start steps)
        (fun steps => Silent.rounds (fun helds => Silent.run steady body _ stay.1) steps start steps) fun results => ?_
      have unused : ¬ (variables.map (·.output)).any live = true := by simpa [List.any_map] using used
      exact run_prune steady replaces next given _ _ (learn_dead agree unused results) others stay.2

theorem runNth_prune {machine machine' : Machine Work V End} {ends : Work → Bool} {live : Value → Bool}
    (steady : machine.Steady ends) (replaces : machine'.Replaces machine) :
    ∀ (regions : List (Region Work)) (taken : Nat) (given : List Bool) (known known' : Known V), Agree live known known' →
      (∀ value ∈ needsOfAll live given regions, live value = true) → endsStayAll ends live regions = true →
      Follows (keep given) (runNth machine regions taken known) (runNth machine' (pruneAll live given regions) taken known')
  | [], _, _, _, _, _, _, _ => by
    unfold runNth
    exact Follows.stop _ (by simp)
  | region :: _, 0, given, known, known', agree, closed, stay => by
    simp only [endsStayAll, Bool.and_eq_true] at stay
    unfold pruneAll runNth
    exact run_prune steady replaces region given known known' agree
      (fun value found => closed value (by simp [needsOfAll, found])) stay.1
  | _ :: others, taken + 1, given, known, known', agree, closed, stay => by
    simp only [endsStayAll, Bool.and_eq_true] at stay
    unfold pruneAll runNth
    exact runNth_prune steady replaces others taken given known known' agree
      (fun value found => closed value (by simp [needsOfAll, found])) stay.2

end

/-! ## A whole function -/

/-- What a function needs if `live` is: all that it gives, its parameters and the state, and whatever these need. -/
def Function.needs (function : Function Work) (live : Value → Bool) : List Value :=
  function.parameters ++ Ori.needs live [] function.body

/-- Which values are live: those that have a bit in this number, or all of them. -/
inductive Live where
  | those (bits : Nat)
  | all

def Live.has : Live → Value → Bool
  | .those bits, value => bits.testBit value
  | .all, _ => true

/-- Looks for what is needed until nothing new turns up, but no more than so many times. The values that were found are a
number that has a bit for each of them. -/
def Function.search (function : Function Work) : Nat → Nat → Nat
  | 0, found => found
  | times + 1, found =>
    let more := (function.needs found.testBit).foldl (fun found value => found ||| 1 <<< value) found
    if more = found then found else function.search times more

/-- Which values are live. Each time the search goes on it has found another one, so it is over before it has looked as
often as there are values. If it were not, everything would stay.

@contract prune.live specifies -/
def Function.live (function : Function Work) : Live :=
  let found := function.search (function.made.length + 1) 0
  if (function.needs found.testBit).all found.testBit then .those found else .all

/-- What the pass makes of a function.

@contract prune.function specifies -/
def Function.prune (function : Function Work) : Function Work where
  context := function.context.filter function.live.has
  parameters := function.parameters
  body := Ori.prune function.live.has [] function.body

/-- The search is complete: whatever a value that stays needs stays as well.

@contract prune.needs proves
@contract prune.live proves -/
theorem Function.live_closed (function : Function Work) :
    ∀ value ∈ function.needs function.live.has, function.live.has value = true := by
  let found := function.search (function.made.length + 1) 0
  by_cases closed : (function.needs found.testBit).all found.testBit = true
  · have is_found : function.live = .those found := ite_eq_left closed
    rw [is_found]
    exact List.all_eq_true.mp closed
  · have is_all : function.live = .all := ite_eq_right closed
    rw [is_all]
    exact fun _ _ => rfl

/-- Removing what nobody uses keeps a function's meaning: if the function gives results, what is left of it gives the same
and takes no more steps, and if the function ends the program, what is left of it ends it in the same way. That asks for
one thing, that everything which can end the program stays.

@contract prune.function proves -/
theorem Function.run_prune {machine machine' : Machine Work V End} {ends : Work → Bool} (steady : machine.Steady ends)
    (replaces : machine'.Replaces machine) (function : Function Work)
    (stay : endsStay ends function.live.has function.body = true) (referred : Held V) (given : List (Held V)) :
    Follows id (function.run machine referred given) (function.prune.run machine' referred given) := by
  have closed := function.live_closed
  have contexts := learn_agrees id function.live.has function.context (function.context.map fun _ => referred)
    (fun _ => none) (fun _ => none) (fun _ _ => rfl) fun _ _ is_live => is_live
  have parameters := learn_agrees id (fun _ => true) function.parameters
    (given ++ List.replicate (function.parameters.length - given.length) none) _ _ contexts fun _ _ _ => rfl
  have all_left : function.parameters.filter (fun _ => true) = function.parameters :=
    List.filter_eq_self.mpr fun _ _ => rfl
  simp only [List.map_id, keep_map, keep_marked, all_left, keep_all] at parameters
  have followed := Ori.run_prune steady replaces function.body [] _ _ parameters
    (fun value found => closed value (List.mem_append_right _ found)) stay
  rw [show (keep [] : List (Held V) → List (Held V)) = id from funext fun _ => by simp [keep]] at followed
  exact followed

end Ori
