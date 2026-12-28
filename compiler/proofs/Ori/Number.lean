/-!
# Numbers survive being written and read

The compiler holds every number in 64 bits, however small its type is, and computes with it in 128 bits. This file says
what that does to the number: reading gives the number that the bits stand for, writing gives back the bits, and a number
that does not fit its type wraps around.

What is modelled: `Number` with its functions `bits`, `read`, `write` and `smallest`, line by line. A `u64` is a
`BitVec 64` and an `i128` is a `BitVec 128`, whose number is `BitVec.toInt`. So shifts, masks and conversions are those of
the machine.

What is not: a type of no bytes, or of more than eight. There the Rust code shifts by more than there is. The theorems ask
for a size from one to eight, and every type of a number that the compiler makes has one.
-/

namespace Ori

/-- What sort of type a value has.

@contract number.kind specifies -/
inductive Kind where
  | state | never | tuple | bool | char | int | uint | way | function | opaque
  deriving DecidableEq, Repr

/-- The type of a number, as far as its bits go.

@contract number.type specifies -/
structure Number where
  kind : Kind
  /-- In bytes. -/
  size : Nat
  deriving DecidableEq, Repr

/-- What the compiler holds a number in. -/
abbrev Word := BitVec 64

/-- What it computes in. -/
abbrev Wide := BitVec 128

namespace Number

/-- @contract number.is_signed specifies -/
def isSigned (n : Number) : Bool :=
  n.kind == .int

/-- @contract number.bits specifies -/
def bits (n : Number) : Nat :=
  n.size * 8

/-- The number that these bits stand for.

@contract number.read specifies -/
def read (n : Number) (bits : Word) : Wide :=
  let unused := 128 - n.bits
  if n.isSigned then
    (bits.setWidth 128 <<< unused).sshiftRight unused
  else
    (bits.setWidth 128 <<< unused) >>> unused

/-- The lowest bits of a number, as many as fit.

@contract number.write specifies -/
def write (n : Number) (number : Wide) : Word :=
  number.setWidth 64 &&& (BitVec.allOnes 64 >>> (64 - n.bits))

/-- The smallest number of the type.

@contract number.smallest specifies -/
def smallest (n : Number) : Wide :=
  if n.isSigned then -(1#128 <<< (n.bits - 1)) else 0#128

/-! ## What they are measured by -/

/-- The sizes that the compiler has numbers of. -/
def Sized (n : Number) : Prop :=
  1 ≤ n.size ∧ n.size ≤ 8

/-- Whether a number belongs to the type. -/
def Holds (n : Number) (x : Int) : Prop :=
  if n.isSigned then -2 ^ (n.bits - 1) ≤ x ∧ x < 2 ^ (n.bits - 1) else 0 ≤ x ∧ x < 2 ^ n.bits

/-- What becomes of a number that has to fit the type: it wraps around. -/
def wrap (n : Number) (x : Int) : Int :=
  if n.isSigned then x.bmod (2 ^ n.bits) else x % 2 ^ n.bits

/-- Whether nothing is set but the bits that the type has. -/
def Fits (n : Number) (word : Word) : Prop :=
  word.toNat < 2 ^ n.bits

/-! ## Shifting there and back is cutting off and extending -/

variable {n : Number}

/-- @contract number.bits proves -/
theorem bits_bounds (sized : n.Sized) : 8 ≤ n.bits ∧ n.bits ≤ 64 := by
  have := sized.1
  have := sized.2
  simp only [bits]
  omega

/-- The powers of two that the bounds are made of, as natural numbers. -/
theorem room (sized : n.Sized) : 2 ^ n.bits = 2 * 2 ^ (n.bits - 1) ∧ 2 ^ n.bits ≤ 2 ^ 64 := by
  have bounds := bits_bounds sized
  constructor
  · rw [← Nat.pow_succ']
    congr 1
    omega
  · exact Nat.pow_le_pow_right (by omega) bounds.2

/-- @contract number.is_signed proves -/
theorem read_signed (sized : n.Sized) (signed : n.isSigned = true) (word : Word) :
    n.read word = (word.setWidth n.bits).signExtend 128 := by
  have bounds := bits_bounds sized
  apply BitVec.eq_of_getLsbD_eq
  intro i inside
  have last : (word.setWidth 128 <<< (128 - n.bits)).msb = word.getLsbD (n.bits - 1) := by
    have back : 127 - (128 - n.bits) = n.bits - 1 := by omega
    have reached : ¬ 127 < 128 - n.bits := by omega
    simp [BitVec.msb_eq_getLsbD_last, back, reached]
  have before : ¬ 128 ≤ i := by omega
  simp only [read, signed, ite_true, BitVec.getLsbD_sshiftRight, BitVec.getLsbD_signExtend, last]
  by_cases low : i < n.bits
  · have shifted : 128 - n.bits + i < 128 := by omega
    have back : 128 - n.bits + i - (128 - n.bits) = i := by omega
    have reached : ¬ 128 - n.bits + i < 128 - n.bits := by omega
    simp [low, shifted, back, inside, before, reached]
  · have outside : ¬ 128 - n.bits + i < 128 := by omega
    have top : n.bits - 1 < n.bits := by omega
    simp [low, outside, inside, BitVec.msb_eq_getLsbD_last, top, before]

/-- @contract number.is_signed proves -/
theorem read_unsigned (sized : n.Sized) (signed : n.isSigned = false) (word : Word) :
    n.read word = (word.setWidth n.bits).setWidth 128 := by
  have bounds := bits_bounds sized
  apply BitVec.eq_of_getLsbD_eq
  intro i inside
  simp only [read, signed, Bool.false_eq_true, ite_false, BitVec.getLsbD_ushiftRight, BitVec.getLsbD_shiftLeft,
    BitVec.getLsbD_setWidth]
  by_cases low : i < n.bits
  · have shifted : 128 - n.bits + i < 128 := by omega
    have back : 128 - n.bits + i - (128 - n.bits) = i := by omega
    have reached : ¬ 128 - n.bits + i < 128 - n.bits := by omega
    simp [low, shifted, back, inside, reached]
  · have outside : ¬ 128 - n.bits + i < 128 := by omega
    simp [low, outside]

theorem write_eq (sized : n.Sized) (number : Wide) :
    n.write number = (number.setWidth n.bits).setWidth 64 := by
  have bounds := bits_bounds sized
  apply BitVec.eq_of_getLsbD_eq
  intro i inside
  simp only [write, BitVec.getLsbD_and, BitVec.getLsbD_ushiftRight, BitVec.getLsbD_setWidth, BitVec.getLsbD_allOnes]
  by_cases low : i < n.bits
  · have shifted : 64 - n.bits + i < 64 := by omega
    simp [low, inside, shifted]
  · have outside : ¬ 64 - n.bits + i < 64 := by omega
    simp [low, outside]

/-- The bits that the type has are the same before and after reading. -/
theorem cut_read (sized : n.Sized) (word : Word) : (n.read word).setWidth n.bits = word.setWidth n.bits := by
  have bounds := bits_bounds sized
  cases signed : n.isSigned
  · rw [read_unsigned sized signed, BitVec.setWidth_setWidth_of_le _ (by omega), BitVec.setWidth_eq]
  · rw [read_signed sized signed]
    apply BitVec.eq_of_getLsbD_eq
    intro i inside
    have before : i < 128 := by omega
    simp only [BitVec.getLsbD_setWidth, BitVec.getLsbD_signExtend]
    simp [inside, before]

/-! ## In numbers -/

theorem toNat_write (sized : n.Sized) (number : Wide) :
    (n.write number).toNat = number.toNat % 2 ^ n.bits := by
  have room := room sized
  have small : number.toNat % 2 ^ n.bits < 2 ^ n.bits := Nat.mod_lt _ (Nat.two_pow_pos _)
  rw [write_eq sized, BitVec.toNat_setWidth, BitVec.toNat_setWidth]
  exact Nat.mod_eq_of_lt (by omega)

/-- Reading gives the number that the lowest bits stand for.

@contract number.read proves -/
theorem toInt_read (sized : n.Sized) (word : Word) : (n.read word).toInt = n.wrap word.toNat := by
  have bounds := bits_bounds sized
  have room := room sized
  unfold wrap
  cases signed : n.isSigned
  · rw [read_unsigned sized signed]
    have small : word.toNat % 2 ^ n.bits < 2 ^ n.bits := Nat.mod_lt _ (Nat.two_pow_pos _)
    simp only [Bool.false_eq_true, ite_false]
    rw [BitVec.toInt_setWidth, BitVec.toNat_setWidth, Int.bmod_eq_of_le_mul_two (by omega) (by omega)]
    simp
  · rw [read_signed sized signed]
    simp only [ite_true]
    rw [BitVec.toInt_signExtend_of_le (by omega), BitVec.toInt_setWidth]

/-- The lowest bits of a number in 128 bits do not depend on whether it is taken as signed. -/
theorem emod_toInt (sized : n.Sized) (number : Wide) :
    number.toInt % (2 ^ n.bits : Nat) = (number.toNat : Int) % (2 ^ n.bits : Nat) := by
  have bounds := bits_bounds sized
  have part : 2 ^ n.bits ∣ 2 ^ 128 := Nat.pow_dvd_pow 2 (by omega)
  have balanced : number.toInt.bmod (2 ^ n.bits) = (number.toNat : Int).bmod (2 ^ n.bits) := by
    rw [BitVec.toInt_eq_toNat_bmod, Int.bmod_bmod_of_dvd part]
  rw [← Int.bmod_emod (x := number.toInt), balanced, Int.bmod_emod]

/-- What does not fit wraps around when it is written.

@contract number.type proves
@contract number.read proves
@contract number.write proves -/
theorem toInt_read_write (sized : n.Sized) (number : Wide) :
    (n.read (n.write number)).toInt = n.wrap number.toInt := by
  have same := emod_toInt sized number
  rw [toInt_read sized, toNat_write sized]
  unfold wrap
  cases n.isSigned
  · simp only [Bool.false_eq_true, ite_false, Int.natCast_emod, Int.natCast_pow, Int.cast_ofNat_Int, Int.emod_emod] at *
    exact same.symm
  · simp only [ite_true]
    rw [Int.natCast_emod, ← same, Int.emod_bmod]

/-- A number of the type stays what it is. -/
theorem wrap_of_holds (sized : n.Sized) {x : Int} (holds : n.Holds x) : n.wrap x = x := by
  have room := room sized
  have half : ((2 ^ (n.bits - 1) : Nat) : Int) = 2 ^ (n.bits - 1) := by simp
  have whole : ((2 ^ n.bits : Nat) : Int) = 2 ^ n.bits := by simp
  unfold wrap
  unfold Holds at holds
  cases signed : n.isSigned <;> simp only [signed, Bool.false_eq_true, ite_false, ite_true] at *
  · exact Int.emod_eq_of_lt holds.1 holds.2
  · exact Int.bmod_eq_of_le_mul_two (by omega) (by omega)

/-- Whatever is wrapped around is a number of the type. -/
theorem holds_wrap (sized : n.Sized) (x : Int) : n.Holds (n.wrap x) := by
  have room := room sized
  have half : ((2 ^ (n.bits - 1) : Nat) : Int) = 2 ^ (n.bits - 1) := by simp
  have whole : ((2 ^ n.bits : Nat) : Int) = 2 ^ n.bits := by simp
  have positive : 0 < 2 ^ n.bits := Nat.two_pow_pos _
  unfold wrap Holds
  cases signed : n.isSigned <;> simp only [Bool.false_eq_true, ite_false, ite_true] at *
  · constructor
    · exact Int.emod_nonneg _ (by omega)
    · exact Int.emod_lt_of_pos _ (by omega)
  · have low := Int.le_bmod (x := x) positive
    have high := Int.bmod_lt (x := x) positive
    omega

/-- Whatever is read is a number of the type. -/
theorem holds_read (sized : n.Sized) (word : Word) : n.Holds (n.read word).toInt := by
  rw [toInt_read sized]
  exact holds_wrap sized _

/-- However small or large the type is, its numbers lie far inside of what 128 bits hold. -/
theorem bounds_of_holds (sized : n.Sized) {x : Int} (holds : n.Holds x) : -2 ^ 63 ≤ x ∧ x < 2 ^ 64 := by
  have bounds := bits_bounds sized
  have half : (2 : Int) ^ (n.bits - 1) ≤ 2 ^ 63 := by
    exact_mod_cast (Nat.pow_le_pow_right (by decide) (by omega) : 2 ^ (n.bits - 1) ≤ 2 ^ 63)
  have whole : (2 : Int) ^ n.bits ≤ 2 ^ 64 := by exact_mod_cast (room sized).2
  unfold Holds at holds
  cases signed : n.isSigned <;> simp only [signed, Bool.false_eq_true, ite_false, ite_true] at holds <;> omega

theorem read_bounds (sized : n.Sized) (word : Word) :
    -2 ^ 63 ≤ (n.read word).toInt ∧ (n.read word).toInt < 2 ^ 64 :=
  bounds_of_holds sized (holds_read sized word)

/-- Wrapping around at 128 bits before changes nothing. -/
theorem wrap_bmod (sized : n.Sized) (x : Int) : n.wrap (x.bmod (2 ^ 128)) = n.wrap x := by
  have bounds := bits_bounds sized
  have part : 2 ^ n.bits ∣ 2 ^ 128 := Nat.pow_dvd_pow 2 (by omega)
  have balanced := Int.bmod_bmod_of_dvd (a := x) part
  have cut : x.bmod (2 ^ 128) % (2 ^ n.bits : Nat) = x % (2 ^ n.bits : Nat) := by
    rw [← Int.bmod_emod (x := x.bmod (2 ^ 128)), balanced, Int.bmod_emod]
  unfold wrap
  cases n.isSigned <;> simp only [Bool.false_eq_true, ite_false, ite_true]
  · simp only [Int.natCast_pow, Int.cast_ofNat_Int] at cut
    exact cut
  · exact balanced

/-! ## The facts that the compiler relies on -/

/-- Only the bits that the type has are ever written.

@contract number.write proves -/
theorem fits_write (sized : n.Sized) (number : Wide) : n.Fits (n.write number) := by
  unfold Fits
  rw [toNat_write sized]
  exact Nat.mod_lt _ (Nat.two_pow_pos _)

/-- A number comes back when it is written and read, exactly if it belongs to the type.

@contract number.read proves
@contract number.write proves -/
theorem read_write_iff (sized : n.Sized) (number : Wide) :
    n.read (n.write number) = number ↔ n.Holds number.toInt := by
  constructor
  · intro back
    rw [← back]
    exact holds_read sized _
  · intro holds
    apply BitVec.eq_of_toInt_eq
    rw [toInt_read_write sized, wrap_of_holds sized holds]

/-- Bits come back when they are read and written, so that nothing that was held gets lost.

@contract number.read proves
@contract number.write proves -/
theorem write_read (sized : n.Sized) {word : Word} (fits : n.Fits word) : n.write (n.read word) = word := by
  rw [write_eq sized, cut_read sized]
  apply BitVec.eq_of_toNat_eq
  unfold Fits at fits
  rw [BitVec.toNat_setWidth, BitVec.toNat_setWidth, Nat.mod_eq_of_lt fits, Nat.mod_eq_of_lt word.isLt]

/-- So different bits are different numbers. -/
theorem read_injective (sized : n.Sized) {a b : Word} (left : n.Fits a) (right : n.Fits b)
    (same : n.read a = n.read b) : a = b := by
  rw [← write_read sized left, ← write_read sized right, same]

/-- The smallest number is what its name says: one of the type, and none of the type is below it.

@contract number.smallest proves -/
theorem smallest_is_smallest (sized : n.Sized) :
    n.Holds n.smallest.toInt ∧ ∀ x, n.Holds x → n.smallest.toInt ≤ x := by
  have value : n.smallest.toInt = if n.isSigned then -2 ^ (n.bits - 1) else 0 := by
    have least := sized.1
    have most := sized.2
    have sizes : n.size = 1 ∨ n.size = 2 ∨ n.size = 3 ∨ n.size = 4 ∨ n.size = 5 ∨ n.size = 6 ∨ n.size = 7 ∨ n.size = 8 := by
      omega
    unfold smallest bits
    cases n.isSigned
    · rfl
    · rcases sizes with size | size | size | size | size | size | size | size <;> rw [size] <;> rfl
  have half : (0 : Int) < 2 ^ (n.bits - 1) := Int.pow_pos (by decide)
  have whole : (0 : Int) < 2 ^ n.bits := Int.pow_pos (by decide)
  rw [value]
  unfold Holds
  cases n.isSigned <;> simp only [Bool.false_eq_true, ite_false, ite_true]
  · exact ⟨⟨Int.le_refl _, whole⟩, fun x holds => holds.1⟩
  · exact ⟨⟨Int.le_refl _, by omega⟩, fun x holds => holds.1⟩

end Number

end Ori
