import Ori.Number

/-!
# What the operations on numbers compute

An operation takes bits, reads them as numbers, computes in 128 bits and writes the result. This file says that this is
right: the result is the exact one, wrapped around where it does not fit, and the operations that say whether it fits say
so exactly.

What is modelled: `compute`, case by case. The numbers of 128 bits are bit vectors with the wrapping operations of the
machine, so that nothing is taken for granted about how much room there is. That there is enough of it is proven.

What is not: too few inputs, where the Rust code ends the compiler. Here an operation always gets two and looks at one of
them if it needs no more.
-/

namespace Ori

/-- What a node does.

@contract operation.kind specifies -/
inductive Op where
  | gamma | theta | const | undef | tuple
  | add | sub | mul | div | rem | and | or | xor | shl | shr | neg | not
  | addOverflow | subOverflow | mulOverflow
  | eq | ne | lt | le | gt | ge
  | cast | call | abort
  deriving DecidableEq, Repr

/-- The number that Rust makes of a `bool`. -/
def truth (yes : Bool) : Wide :=
  if yes then 1#128 else 0#128

/-- The outputs of an operation on numbers, or `none` if it is not defined for them. `of` is the type of the first input
and `result` that of the first output. Operations with a single output leave the second at 0.

@contract operation.compute specifies -/
def compute (op : Op) (of result : Number) (a b : Word) : Option (Word × Word) :=
  let x := of.read a
  let y := of.read b
  let one (number : Wide) : Option (Word × Word) := some (result.write number, 0#64)
  let checked (exact : Wide) : Option (Word × Word) :=
    let bits := result.write exact
    some (bits, if result.read bits != exact then 1#64 else 0#64)
  let divisor := if y != 0#128 && !(y == -1#128 && x == of.smallest) then some y else none
  let shift := b.toNat % 2 ^ 32 % of.bits
  match op with
  | .add => one (x + y)
  | .sub => one (x - y)
  | .mul => one (x * y)
  | .div => divisor.bind fun by_ => one (x.sdiv by_)
  | .rem => divisor.bind fun by_ => one (x.srem by_)
  | .and => one (x &&& y)
  | .or => one (x ||| y)
  | .xor => one (x ^^^ y)
  | .shl => one (x <<< shift)
  | .shr => one (x.sshiftRight shift)
  | .neg => one (-x)
  | .not => if of.kind = .bool then one (1#128 - x) else one (~~~x)
  | .addOverflow => checked (x + y)
  | .subOverflow => checked (x - y)
  | .mulOverflow => if x.smulOverflow y then some (result.write (x * y), 1#64) else checked (x * y)
  | .eq => one (truth (x == y))
  | .ne => one (truth (x != y))
  | .lt => one (truth (x.slt y))
  | .le => one (truth (x.sle y))
  | .gt => one (truth (y.slt x))
  | .ge => one (truth (y.sle x))
  | .cast => one x
  | .gamma | .theta | .const | .undef | .tuple | .call | .abort => none

/-! ## What they are measured by -/

/-- What an operation gives where numbers have no bounds. -/
def exact : Op → Int → Int → Option Int
  | .add, x, y | .addOverflow, x, y => some (x + y)
  | .sub, x, y | .subOverflow, x, y => some (x - y)
  | .mul, x, y | .mulOverflow, x, y => some (x * y)
  | .div, x, y => some (x.tdiv y)
  | .rem, x, y => some (x.tmod y)
  | .neg, x, _ => some (-x)
  | .eq, x, y => some (if x = y then 1 else 0)
  | .ne, x, y => some (if x = y then 0 else 1)
  | .lt, x, y => some (if x < y then 1 else 0)
  | .le, x, y => some (if x ≤ y then 1 else 0)
  | .gt, x, y => some (if y < x then 1 else 0)
  | .ge, x, y => some (if y ≤ x then 1 else 0)
  | .cast, x, _ => some x
  | _, _, _ => none

variable {of result : Number} {op : Op} {a b first second : Word}

theorem toInt_truth (yes : Bool) : (truth yes).toInt = if yes then 1 else 0 := by
  cases yes <;> rfl

theorem toInt_beq (x y : Wide) : (x == y) = decide (x.toInt = y.toInt) := by
  rw [Bool.eq_iff_iff]
  simp [BitVec.toInt_inj]

/-- The divisor that `compute` uses is there exactly if the division is defined. -/
theorem divisor_defined {x y : Wide} {give : Wide → Word × Word} :
    (if y != 0#128 && !(y == -1#128 && x == of.smallest) then some y else none).bind (fun by_ => some (give by_))
      = some (first, second) →
    give y = (first, second) := by
  split <;> simp

/-! ## The facts that the compiler relies on -/

/-- An operation gives the exact result, wrapped around where it does not fit. Division rounds towards zero, and the
remainder has the sign of the number that is divided.

@contract operation.kind proves
@contract operation.compute proves -/
theorem compute_wraps (sizedResult : result.Sized) {z : Int}
    (known : exact op (of.read a).toInt (of.read b).toInt = some z)
    (given : compute op of result a b = some (first, second)) :
    (result.read first).toInt = result.wrap z := by
  have written (number : Wide) (same : result.wrap number.toInt = result.wrap z) :
      (result.read (result.write number)).toInt = result.wrap z := by
    rw [Number.toInt_read_write sizedResult, same]
  cases op <;> simp only [exact, Option.some.injEq, reduceCtorEq] at known <;> subst known <;>
    simp only [compute, Option.some.injEq, Prod.mk.injEq] at given
  case add | addOverflow =>
    obtain ⟨rfl, -⟩ := given
    exact written _ (by rw [BitVec.toInt_add, Number.wrap_bmod sizedResult])
  case sub | subOverflow =>
    obtain ⟨rfl, -⟩ := given
    exact written _ (by rw [BitVec.toInt_sub, Number.wrap_bmod sizedResult])
  case mul =>
    obtain ⟨rfl, -⟩ := given
    exact written _ (by rw [BitVec.toInt_mul, Number.wrap_bmod sizedResult])
  case mulOverflow =>
    have first_ : result.write (of.read a * of.read b) = first := by
      split at given <;> simp_all
    subst first_
    exact written _ (by rw [BitVec.toInt_mul, Number.wrap_bmod sizedResult])
  case neg =>
    obtain ⟨rfl, -⟩ := given
    exact written _ (by rw [BitVec.toInt_neg, Number.wrap_bmod sizedResult])
  case cast =>
    obtain ⟨rfl, -⟩ := given
    exact written _ rfl
  case div =>
    have found := divisor_defined given
    simp only [Prod.mk.injEq] at found
    obtain ⟨rfl, -⟩ := found
    exact written _ (by rw [BitVec.toInt_sdiv, Number.wrap_bmod sizedResult])
  case rem =>
    have found := divisor_defined given
    simp only [Prod.mk.injEq] at found
    obtain ⟨rfl, -⟩ := found
    exact written _ (by rw [BitVec.toInt_srem])
  all_goals
    obtain ⟨rfl, -⟩ := given
    exact written _ (by simp [toInt_truth, toInt_beq, bne, BitVec.slt_eq_decide, BitVec.sle_eq_decide])

/-- Rust ends a program whose `+`, `-` or negation has no room for the result, or lets it wrap around, depending on how
the program was built. The 128 bits that `compute` works in always have room.

@contract number.read proves -/
theorem sums_have_room (sizedOf : of.Sized) :
    (of.read a + of.read b).toInt = (of.read a).toInt + (of.read b).toInt
      ∧ (of.read a - of.read b).toInt = (of.read a).toInt - (of.read b).toInt
      ∧ (-of.read a).toInt = -(of.read a).toInt := by
  have x := Number.read_bounds sizedOf a
  have y := Number.read_bounds sizedOf b
  refine ⟨?_, ?_, ?_⟩
  · rw [BitVec.toInt_add, Int.bmod_eq_of_le_mul_two (by omega) (by omega)]
  · rw [BitVec.toInt_sub, Int.bmod_eq_of_le_mul_two (by omega) (by omega)]
  · rw [BitVec.toInt_neg, Int.bmod_eq_of_le_mul_two (by omega) (by omega)]

/-- The operations that say whether the result fits say so exactly, also where even 128 bits have no room for it.

@contract operation.compute proves -/
theorem overflow_is_exact (sizedOf : of.Sized) (sizedResult : result.Sized) {z : Int}
    (asks : op = .addOverflow ∨ op = .subOverflow ∨ op = .mulOverflow)
    (known : exact op (of.read a).toInt (of.read b).toInt = some z)
    (given : compute op of result a b = some (first, second)) :
    (second = 0#64 ∧ result.Holds z) ∨ (second = 1#64 ∧ ¬ result.Holds z) := by
  have compared (number : Wide) (value : number.toInt = z)
      (said : (if result.read (result.write number) != number then 1#64 else 0#64) = second) :
      (second = 0#64 ∧ result.Holds z) ∨ (second = 1#64 ∧ ¬ result.Holds z) := by
    have back := Number.read_write_iff sizedResult number
    rw [value] at back
    by_cases same : result.read (result.write number) = number
    · left
      simp only [same, bne_self_eq_false, Bool.false_eq_true, ite_false] at said
      exact ⟨said.symm, back.mp same⟩
    · right
      simp only [bne_iff_ne, ne_eq, same, not_false_eq_true, ite_true] at said
      exact ⟨said.symm, fun holds => same (back.mpr holds)⟩
  have room := sums_have_room (a := a) (b := b) sizedOf
  rcases asks with rfl | rfl | rfl <;> simp only [exact, Option.some.injEq] at known <;> subst known <;>
    simp only [compute, Option.some.injEq, Prod.mk.injEq] at given
  · exact compared _ room.1 given.2
  · exact compared _ room.2.1 given.2
  · split at given
    case isTrue beyond =>
      right
      simp only [Option.some.injEq, Prod.mk.injEq] at given
      refine ⟨given.2.symm, fun holds => ?_⟩
      have bounds := Number.bounds_of_holds sizedResult holds
      simp only [BitVec.smulOverflow, Bool.or_eq_true, decide_eq_true_eq] at beyond
      omega
    case isFalse within =>
      simp only [Option.some.injEq, Prod.mk.injEq] at given
      exact compared _ (BitVec.toInt_mul_of_not_smulOverflow within) given.2

/-- Division is undefined exactly for a zero divisor, and for the smallest number divided by -1.

@contract operation.compute proves -/
theorem division_undefined_iff (division : op = .div ∨ op = .rem) :
    compute op of result a b = none ↔
      (of.read b).toInt = 0 ∨ ((of.read b).toInt = -1 ∧ (of.read a).toInt = of.smallest.toInt) := by
  have zero : (of.read b).toInt = 0 ↔ of.read b = 0#128 := by
    rw [← BitVec.toInt_inj]
    rfl
  have minus : (of.read b).toInt = -1 ↔ of.read b = -1#128 := by
    rw [← BitVec.toInt_inj]
    rfl
  rw [zero, minus, BitVec.toInt_inj]
  rcases division with rfl | rfl <;> simp only [compute] <;> split <;> simp_all <;> grind

/-- What an operation gives fits the type of its result, and what a second output says is 0 or 1.

@contract operation.compute proves -/
theorem compute_fits (sizedResult : result.Sized) (given : compute op of result a b = some (first, second)) :
    result.Fits first ∧ (second = 0#64 ∨ second = 1#64) := by
  have fits := Number.fits_write sizedResult
  cases op <;> simp only [compute, Option.some.injEq, Prod.mk.injEq, reduceCtorEq] at given
  case div | rem =>
    have found := divisor_defined given
    simp only [Prod.mk.injEq] at found
    obtain ⟨rfl, rfl⟩ := found
    exact ⟨fits _, .inl rfl⟩
  case not | mulOverflow =>
    split at given <;> simp only [Option.some.injEq, Prod.mk.injEq] at given <;> obtain ⟨rfl, rfl⟩ := given <;>
      refine ⟨fits _, ?_⟩ <;> (try split) <;> simp
  all_goals
    obtain ⟨rfl, rfl⟩ := given
    refine ⟨fits _, ?_⟩
    first
      | exact .inl rfl
      | split <;> simp

/-- Shifting to the left is multiplying by a power of two. Only so many bits of the second number count as the width of
the first one needs.

@contract operation.compute proves -/
theorem compute_shl (sizedResult : result.Sized) (given : compute .shl of result a b = some (first, second)) :
    (result.read first).toInt = result.wrap ((of.read a).toInt * 2 ^ (b.toNat % 2 ^ 32 % of.bits)) := by
  simp only [compute, Option.some.injEq, Prod.mk.injEq] at given
  obtain ⟨rfl, -⟩ := given
  rw [Number.toInt_read_write sizedResult, BitVec.toInt_shiftLeft, BitVec.toInt_eq_toNat_bmod (of.read a),
    ← Number.wrap_bmod sizedResult (Int.bmod _ _ * _), Int.bmod_mul_bmod, Nat.shiftLeft_eq]
  simp

/-- Dividing by something positive never leads out of a type. -/
theorem holds_div {n : Number} {x d : Int} (holds : n.Holds x) (positive : 0 < d) : n.Holds (x / d) := by
  have half : (0 : Int) < 2 ^ (n.bits - 1) := Int.pow_pos (by decide)
  have whole : (0 : Int) < 2 ^ n.bits := Int.pow_pos (by decide)
  have above {top : Int} (some_ : 0 < top) (below : x < top) : x / d < top := by
    rw [Int.ediv_lt_iff_lt_mul positive]
    have grows := Int.mul_le_mul_of_nonneg_left (show 1 ≤ d from positive) (Int.le_of_lt some_)
    omega
  unfold Number.Holds at *
  cases signed : n.isSigned <;> simp only [signed, Bool.false_eq_true, ite_false, ite_true] at holds ⊢
  · exact ⟨Int.ediv_nonneg holds.1 (Int.le_of_lt positive), above whole holds.2⟩
  · refine ⟨?_, above half holds.2⟩
    rw [Int.le_ediv_iff_mul_le positive]
    have grows := Int.mul_le_mul_of_nonneg_left (show 1 ≤ d from positive) (Int.le_of_lt half)
    have turned := Int.neg_mul (2 ^ (n.bits - 1)) d
    omega

/-- Shifting to the right is dividing by a power of two, rounded down.

@contract operation.compute proves -/
theorem compute_shr (sizedOf : of.Sized) (given : compute .shr of of a b = some (first, second)) :
    (of.read first).toInt = (of.read a).toInt / 2 ^ (b.toNat % 2 ^ 32 % of.bits) := by
  simp only [compute, Option.some.injEq, Prod.mk.injEq] at given
  obtain ⟨rfl, -⟩ := given
  rw [Number.toInt_read_write sizedOf, BitVec.toInt_sshiftRight, Int.shiftRight_eq_div_pow]
  have divided := holds_div (Number.holds_read sizedOf a) (d := 2 ^ (b.toNat % 2 ^ 32 % of.bits)) (Int.pow_pos (by decide))
  exact_mod_cast Number.wrap_of_holds sizedOf divided

/-- Whether numbers are signed makes no difference to the bits of these results, so that a processor needs only one
instruction for both.

@contract number.kind proves
@contract operation.compute proves -/
theorem compute_ignores_sign {size : Nat} (sized : 1 ≤ size ∧ size ≤ 8)
    (ignores : op ∈ [.add, .sub, .mul, .and, .or, .xor, .shl, .neg, .not]) :
    compute op ⟨.int, size⟩ ⟨.int, size⟩ a b = compute op ⟨.uint, size⟩ ⟨.uint, size⟩ a b := by
  have signed : Number.Sized ⟨.int, size⟩ := sized
  have unsigned : Number.Sized ⟨.uint, size⟩ := sized
  have narrow : Number.bits ⟨.uint, size⟩ ≤ 128 := Nat.le_trans (Number.bits_bounds unsigned).2 (by decide)
  have same (word : Word) : (Number.read ⟨.int, size⟩ word).setWidth (Number.bits ⟨.uint, size⟩)
      = (Number.read ⟨.uint, size⟩ word).setWidth (Number.bits ⟨.uint, size⟩) :=
    (Number.cut_read signed word).trans (Number.cut_read unsigned word).symm
  have written (x y : Wide)
      (cut : x.setWidth (Number.bits ⟨.uint, size⟩) = y.setWidth (Number.bits ⟨.uint, size⟩)) :
      Number.write ⟨.int, size⟩ x = Number.write ⟨.uint, size⟩ y := by
    rw [Number.write_eq signed, Number.write_eq unsigned]
    exact congrArg (BitVec.setWidth 64) cut
  simp only [List.mem_cons, List.not_mem_nil, or_false] at ignores
  rcases ignores with rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl <;>
    simp only [compute, reduceCtorEq, ite_false, Option.some.injEq, Prod.mk.injEq, and_true] <;> apply written
  · rw [BitVec.setWidth_add _ _ narrow, BitVec.setWidth_add _ _ narrow, same, same]
  · rw [BitVec.sub_eq_add_neg, BitVec.sub_eq_add_neg, BitVec.setWidth_add _ _ narrow, BitVec.setWidth_add _ _ narrow,
      BitVec.setWidth_neg_of_le narrow, BitVec.setWidth_neg_of_le narrow, same, same]
  · rw [BitVec.setWidth_mul _ _ narrow, BitVec.setWidth_mul _ _ narrow, same, same]
  · rw [BitVec.setWidth_and, BitVec.setWidth_and, same, same]
  · rw [BitVec.setWidth_or, BitVec.setWidth_or, same, same]
  · rw [BitVec.setWidth_xor, BitVec.setWidth_xor, same, same]
  · rw [BitVec.setWidth_shiftLeft_of_le narrow, BitVec.setWidth_shiftLeft_of_le narrow, same]
    rfl
  · rw [BitVec.setWidth_neg_of_le narrow, BitVec.setWidth_neg_of_le narrow, same]
  · rw [BitVec.setWidth_not narrow, BitVec.setWidth_not narrow, same]

/-- Nor does it make one to the question whether two numbers are the same.

@contract number.kind proves
@contract operation.compute proves -/
theorem equality_ignores_sign {size : Nat} (sized : 1 ≤ size ∧ size ≤ 8) (ignores : op ∈ [.eq, .ne]) :
    compute op ⟨.int, size⟩ result a b = compute op ⟨.uint, size⟩ result a b := by
  have known {n : Number} (sizedN : n.Sized) : (n.read a == n.read b) = (a.setWidth n.bits == b.setWidth n.bits) := by
    rw [Bool.eq_iff_iff]
    simp only [beq_iff_eq]
    constructor
    · intro same
      rw [← Number.cut_read sizedN, ← Number.cut_read sizedN, same]
    · intro same
      cases sign : n.isSigned
      · rw [Number.read_unsigned sizedN sign, Number.read_unsigned sizedN sign, same]
      · rw [Number.read_signed sizedN sign, Number.read_signed sizedN sign, same]
  have signed := known (n := ⟨.int, size⟩) sized
  have unsigned := known (n := ⟨.uint, size⟩) sized
  have both : (Number.read ⟨.int, size⟩ a == Number.read ⟨.int, size⟩ b)
      = (Number.read ⟨.uint, size⟩ a == Number.read ⟨.uint, size⟩ b) := signed.trans unsigned.symm
  simp only [List.mem_cons, List.not_mem_nil, or_false] at ignores
  rcases ignores with rfl | rfl <;> simp only [compute, bne, both]

/-- What works on single bits can work on the bits as they are held.

@contract operation.compute proves -/
theorem compute_on_bits (sizedOf : of.Sized) (left : of.Fits a) (right : of.Fits b) :
    compute .and of of a b = some (a &&& b, 0#64)
      ∧ compute .or of of a b = some (a ||| b, 0#64)
      ∧ compute .xor of of a b = some (a ^^^ b, 0#64) := by
  have whole {word : Word} (fits : of.Fits word) : (word.setWidth of.bits).setWidth 64 = word := by
    have back := Number.write_read sizedOf fits
    rwa [Number.write_eq sizedOf, Number.cut_read sizedOf] at back
  simp only [compute, Number.write_eq sizedOf, BitVec.setWidth_and, BitVec.setWidth_or, BitVec.setWidth_xor,
    Number.cut_read sizedOf, whole left, whole right, and_self]

end Ori
