import Lean.Compiler.ExternAttr
import Lean.Compiler.ImplementedByAttr
import Lean.DeclarationRange
import Lean.DocString
import Lean.Util.CollectAxioms

/-!
# What everything here comes down to

`lake env listed Some.function Some.Module Another.Module` writes a line for each constant of these modules, with tabs
between:

- its module and its name,
- whether it is a `theorem` that somebody has written, or something `else`,
- the axioms that Lean counts for it, and behind those the ones that are unsafe,
- `about` if the comment above it says that it stands for code of the compiler,
- `asked` if the function comes to it,
- `replaced` if something else runs in its place than what the theorems see.
-/

open Lean

namespace Listed

/-- The constants that the terms of one use. What runs in place of a function that may not end is another constant, and only
that one says what the function uses. -/
def parts (env : Environment) (info : ConstantInfo) : Array Name :=
  let value := (info.value? (allowOpaque := true)).map (·.getUsedConstants)
  let runs := Compiler.mkUnsafeRecName info.name
  let made := if let .inductInfo info := info then info.ctors.toArray else #[]
  info.type.getUsedConstants ++ value.getD #[] ++ made ++ if env.contains runs then #[runs] else #[]

/-- Everything that a constant comes to, as far as it stands in these modules. -/
partial def reached (env : Environment) (modules : Array ModuleIdx) (constant : Name) (seen : NameSet) : NameSet :=
  let isHere := (env.getModuleIdxFor? constant).any fun module => modules.any (·.toNat == module.toNat)
  match env.find? constant with
  | some info =>
    if isHere && !seen.contains constant then
      (parts env info).foldl (init := seen.insert constant) fun seen part => reached env modules part seen
    else seen
  | none => seen

def isUnsafe (env : Environment) (constant : Name) : Bool :=
  (env.find? constant).any (·.isUnsafe)

/-- Whether something runs that no theorem says anything about: code from elsewhere, or a function that may not end or that
does something unsafe. What Lean itself makes to run a function has a name that nobody writes. -/
def isReplaced (env : Environment) (info : ConstantInfo) : Bool :=
  let runsOther := (Compiler.getImplementedBy? env info.name).isSome || isExtern env info.name
  !info.name.isInternalDetail && (runsOther || info.isUnsafe || info.isPartial || info matches .opaqueInfo _)

/-- Whether something is the definition of a contract, as a line in the comment above it says. -/
def isAbout (env : Environment) (constant : Name) : IO Bool := do
  let comment := (← findSimpleDocString? env constant).getD ""
  return (comment.splitOn "\n").any fun line => line.startsWith "@contract " && (line.splitOn " ").contains "specifies"

def run (function : Name) (names : Array Name) : IO Unit := do
  initSearchPath (← findSysroot)
  let env ← importModules (names.map fun name => { module := name : Import }) {}
  unless env.contains function do throw <| IO.userError s!"there is no {function}"
  let modules := names.filterMap env.getModuleIdx?
  let asked := reached env modules function {}
  for module in modules do
    for info in env.header.moduleData[module.toNat]!.constants do
      let isTheorem := info matches .thmInfo _
      let isWritten := (declRangeExt.find? (level := .server) env info.name).isSome
      let isAbout ← isAbout env info.name
      let (axioms, _) ← (collectAxioms info.name : CoreM _).toIO { fileName := "", fileMap := default } { env }
      let (notSafe, safe) := axioms.partition (isUnsafe env)
      let words (names : Array Name) := " ".intercalate (names.toList.map toString)
      IO.println ("\t".intercalate [toString env.header.moduleNames[module.toNat]!, toString info.name,
        if isTheorem && isWritten then "theorem" else "else", words safe, words notSafe,
        if isAbout then "about" else "", if asked.contains info.name then "asked" else "",
        if isReplaced env info then "replaced" else ""])

end Listed

def main : List String → IO Unit
  | function :: modules => Listed.run function.toName (modules.toArray.map String.toName)
  | [] => throw <| IO.userError "say which function, and in which modules"
