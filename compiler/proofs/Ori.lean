import Ori.Number
import Ori.Compute
import Ori.Graph
import Ori.Machine
import Ori.Follows
import Ori.Prune
import Ori.Order
import Ori.Program

/-!
# What is proven about the compiler

Every file here says in its first lines which part of the compiler it is about, what is modelled and what is not.

A theorem speaks of a definition, and says something about the compiler only as far as that does the same as the Rust code.
So the code, the definition, what is proven about it, and the test that compares the two belong together. They name one
contract, each in a line of its own in the comment above it. Its name is that of a rule, and stays when a function gets
another one:

- `@contract number.read implements` above the Rust code,
- `@contract number.read specifies` above the definition here, of which there is only one,
- `@contract number.read proves` above a theorem that is stated with that definition,
- `@contract number.read tests` above a test that compares the two.
-/
