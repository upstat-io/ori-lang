/-!
# A function as a graph

The compiler holds a function in columns: which node does what, where its inputs begin, which region belongs to which node.
Here the same graph is a tree, so that what lies in a region is written inside of the node that the region belongs to.

What is modelled: nodes with their inputs and outputs, choices and loops with their regions, the arguments and results of
regions, and the values, which are known by their numbers.

What is not: the numbers of nodes and regions, which only say where something stands in a column, and the tables beside
the graph for types, places in the source, texts and the variables that a debugger shows. Nor are graphs that no
column can hold a tree of, such as a loop whose inputs are more than its outputs: the compiler checks for them.
-/

namespace Ori

/-- What an output of a node or an argument of a region holds is known by its number. -/
abbrev Value := Nat

/-- What a loop carries from one round to the next. -/
structure Variable where
  /-- What it starts with: an input of the loop. -/
  input : Value
  /-- What it holds during a round: an argument of the loop's region. -/
  argument : Value
  /-- What it holds after the last round: an output of the loop. -/
  output : Value
  deriving Repr

/-- What is left of a region from some place on: its nodes, one after another, and at the end its results. `Work` is what a
node can do besides choosing and looping.

@contract graph.region specifies -/
inductive Region (Work : Type) where
  /-- The end of a region. -/
  | gives (results : List Value)
  /-- A node without regions. -/
  | plain (work : Work) (inputs outputs : List Value) (next : Region Work)
  /-- A node that runs one of its regions. The results of that become its outputs. -/
  | choice (selector : Value) (regions : List (Region Work)) (outputs : List Value) (next : Region Work)
  /-- A node that runs its region again and again. The first result of the region says whether to go round once more. The
  others are what the variables hold in the next round, or after the last one. -/
  | loop (variables : List Variable) (body : Region Work) (next : Region Work)

/-- A whole function. Its own region takes what the function refers to, then its parameters, the last of which is the
state. -/
structure Function (Work : Type) where
  context : List Value
  parameters : List Value
  body : Region Work

variable {Work : Type}

mutual

/-- The values that are made in a region or in one inside of it. -/
def Region.made : Region Work → List Value
  | .gives _ => []
  | .plain _ _ outputs next => outputs ++ next.made
  | .choice _ regions outputs next => madeAll regions ++ outputs ++ next.made
  | .loop variables body next => variables.map (·.argument) ++ body.made ++ variables.map (·.output) ++ next.made

def madeAll : List (Region Work) → List Value
  | [] => []
  | region :: others => region.made ++ madeAll others

end

def Function.made (function : Function Work) : List Value :=
  function.context ++ function.parameters ++ function.body.made

end Ori
