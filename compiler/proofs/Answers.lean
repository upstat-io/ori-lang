import Ori

/-!
# Says what the definitions give

A definition that differs from the Rust code proves nothing about it. So this program reads cases, one in each line, and
answers each in a line of its own with what the definitions give. A test asks the Rust code the same and compares.

A case is a list of words: what is asked, then what it is asked about. Lists begin with the number of their entries.
-/

open Ori

namespace Answers

/-- Reads something from the words of a case and leaves the others. -/
abbrev Read (α : Type) := StateT (List String) (Except String) α

def word : Read String := do
  match ← get with
  | [] => throw "the case ends too early"
  | first :: others =>
    set others
    return first

def number : Read Nat := do
  let text ← word
  match text.toNat? with
  | some number => return number
  | none => throw s!"{text} is no number"

def bits : Read Word :=
  return BitVec.ofNat 64 (← number)

def many {α : Type} (one : Read α) : Read (List α) := do
  let mut found := #[]
  for _ in [0:← number] do
    found := found.push (← one)
  return found.toList

/-- Each of these with its name, which is what it is called here but in small letters. -/
def named {α : Type} [Repr α] (all : List α) : List (String × α) :=
  all.map fun one => (((reprStr one).splitOn ".").getLast!.toLower, one)

def kinds : List (String × Kind) :=
  named [.state, .never, .tuple, .bool, .char, .int, .uint, .way, .function, .opaque]

def ops : List (String × Op) :=
  named [.gamma, .theta, .const, .undef, .tuple, .add, .sub, .mul, .div, .rem, .and, .or, .xor, .shl, .shr, .neg, .not,
    .addOverflow, .subOverflow, .mulOverflow, .eq, .ne, .lt, .le, .gt, .ge, .cast, .call, .abort]

/-- Reads the name of one of these. -/
def oneOf {α : Type} (all : List (String × α)) : Read α := do
  let text ← word
  match all.lookup text with
  | some one => return one
  | none => throw s!"{text} is unknown"

def nameOf {α : Type} [BEq α] (all : List (String × α)) (one : α) : String :=
  ((all.find? (·.2 == one)).map (·.1)).getD "nameless"

def type : Read Number :=
  return { kind := ← oneOf kinds, size := ← number }

/-! ## Functions as words -/

def work : Read Work := do
  match ← word with
  | "const" => return .const (← bits)
  | "undef" => return .undef
  | "tuple" => return .tuple
  | "number" => return .number (← oneOf ops) (← type) (← type)
  | "call" => return .call (← word)
  | "abort" => return .abort
  | other => throw s!"no node does {other}"

partial def region : Read (Region Work) := do
  match ← word with
  | "gives" => return .gives (← many number)
  | "plain" => return .plain (← work) (← many number) (← many number) (← region)
  | "choice" => return .choice (← number) (← many region) (← many number) (← region)
  | "loop" =>
    let variable_ := return { input := ← number, argument := ← number, output := ← number }
    return .loop (← many variable_) (← region) (← region)
  | other => throw s!"{other} is no part of a region"

def function : Read (Function Work) :=
  return { context := ← many number, parameters := ← many number, body := ← region }

def listed {α : Type} (words : α → List String) (all : List α) : List String :=
  toString all.length :: all.flatMap words

def numbers : List Nat → List String :=
  listed fun number => [toString number]

def typeWords (number : Number) : List String :=
  [nameOf kinds number.kind, toString number.size]

def workWords : Work → List String
  | .const bits => ["const", toString bits.toNat]
  | .undef => ["undef"]
  | .tuple => ["tuple"]
  | .number op of result => ["number", nameOf ops op] ++ typeWords of ++ typeWords result
  | .call symbol => ["call", symbol]
  | .abort => ["abort"]

partial def regionWords : Region Work → List String
  | .gives results => "gives" :: numbers results
  | .plain work inputs outputs next =>
    "plain" :: workWords work ++ numbers inputs ++ numbers outputs ++ regionWords next
  | .choice selector regions outputs next =>
    "choice" :: toString selector :: listed regionWords regions ++ numbers outputs ++ regionWords next
  | .loop variables body next =>
    let variableWords (one : Variable) := [toString one.input, toString one.argument, toString one.output]
    "loop" :: listed variableWords variables ++ regionWords body ++ regionWords next

def functionWords (function : Function Work) : List String :=
  numbers function.context ++ numbers function.parameters ++ regionWords function.body

/-! ## Programs that run -/

/-- What has been asked of the world, the last first. -/
abbrev Log := List (String × List Word)

/-- A world that writes down what is asked of it. What it answers to `mix` depends on all that has been asked before, so it
matters in which order calls reach it. -/
def world : World Log := fun symbol arguments log =>
  let log := (symbol, arguments) :: log
  let mixed := (log.reverse.flatMap (·.2)).foldl (init := 0#64) fun mixed word => mixed * 31 + word + 1
  match symbol with
  | "log" => some (0, log)
  | "mix" => some (mixed, log)
  | _ => none

def logWords (log : Log) : List String :=
  listed (fun (symbol, arguments) => symbol :: numbers (arguments.map (·.toNat))) log.reverse

def runWords (steps depth : Nat) (program : Program) (symbol : String) (arguments : List Word) : List String :=
  match call program world depth symbol arguments [] steps with
  | .ok ([some (.bits bits), some (.state log)], left) => ["gives", toString bits.toNat, toString left] ++ logWords log
  | .ok ([none, some (.state log)], left) => ["gives", "nothing", toString left] ++ logWords log
  | .ok _ => ["gives something else"]
  | .error (.ended (.abort log)) => "abort" :: logWords log
  | .error (.ended (.unknown symbol log)) => ["unknown", symbol] ++ logWords log
  | .error .undefined => ["undefined"]
  | .error .steps => ["steps"]
  | .error .depth => ["depth"]
  | .error (.missing value) => ["missing", toString value]

/-- Reads a program and what to call in it, and says how the call ends for the program that `change` makes of it. -/
def run (change : Program → Program) : Read (List String) := do
  let steps ← number
  let depth ← number
  let symbol ← word
  let arguments ← many bits
  let functions ← many (return (← word, ← function))
  let program := change fun symbol => functions.lookup symbol
  -- What it makes of a function is worked out here once, and not again at each call.
  let functions := functions.map fun (symbol, _) => (symbol, program symbol)
  return runWords steps depth (fun symbol => (functions.lookup symbol).join) symbol arguments

/-! ## What can be asked -/

def answer : Read (List String) := do
  match ← word with
  | "type" =>
    let of ← type
    return [toString of.isSigned, toString of.bits, toString of.smallest.toInt]
  | "read" => return [toString ((← type).read (← bits)).toInt]
  | "write" =>
    let to ← type
    let text ← word
    let some number := text.toInt? | throw s!"{text} is no number"
    return [toString (to.write (BitVec.ofInt 128 number)).toNat]
  | "compute" =>
    match compute (← oneOf ops) (← type) (← type) (← bits) (← bits) with
    | some (first, second) => return [toString first.toNat, toString second.toNat]
    | none => return ["undefined"]
  | "run" => run id
  | "run-pruned" => run Program.prune
  | "prune" => return functionWords (← function).prune
  | "places" =>
    let function ← function
    let reachWords (reach : Reach) := [toString reach.value, toString reach.first, toString reach.last]
    let useWords (use : Use) := [toString use.value, toString use.place]
    return toString (size function.body) :: listed reachWords function.reaches ++ listed useWords (uses function.body 0)
  | "accepts" =>
    let function ← function
    let stays := endsStay Work.ends function.live.has function.body
    return [toString function.isInOrder, toString function.isChecked, toString stays]
  | other => throw s!"{other} cannot be asked"

/-- Reads a whole case, up to its end. -/
def answerTo (line : String) : String :=
  match answer.run (line.splitOn " ") with
  | .ok (words, []) => " ".intercalate words
  | .ok (_, _) => "error: the case goes on behind its end"
  | .error message => s!"error: {message}"

end Answers

def main : IO Unit := do
  let input ← IO.getStdin
  let output ← IO.getStdout
  repeat
    let line ← input.getLine
    if line.isEmpty then break
    output.putStrLn (Answers.answerTo (line.trimAsciiEnd.toString))
  output.flush
