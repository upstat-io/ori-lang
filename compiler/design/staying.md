# How a change to one function is built

After a change inside of one function, a compiler that stays in memory builds a program of 104,468 lines in 2 ms of
processor time. To build all of it takes about 2.5 s. This says what makes that possible, what it costs, and what it
cannot do yet.

`ori --stay` with the usual options starts such a compiler. Each line on its standard input asks for a build, and each
build answers with one line: `built all`, `built only` and the path of a function, `built nothing` or `failed`.

## The idea

What is known about a program is never taken back. A function that has changed becomes a second definition beside the
first one. Only that definition is read, checked and compiled, and everything that is known about the others stays true.
The first definition goes on giving the name and the signature to all others, and its place in the program leads to the
new code.

rustc keeps the results of the last build as well, but each of them has to be shown to be still valid. Those checks go
through what the results were made from, so even a small change costs time that grows with the program. For the same change
rustc needs 1.45 s on the laptop that the benchmarks run on, and ori without staying 1.14 s.

If the change is not inside of one function, or something has to be said about the program, all of it is built again. So
the result is always what a compiler makes that has just been started. The tests compare the two after every step.

## What has to be true

**Of the front end**

- Everything it finds out belongs to a definition and does not change later. rustc's queries are made like that already.
- A new definition can come after everything else is done. In rustc the resolver is dropped before that, and the lists of
  definitions and of syntax trees are closed. Here the resolver stays, and both lists stay open.
- The signature is the same, since everything that calls the function was checked against it. That is why only a change
  between the braces is taken in.
- Whatever depends on the whole program is followed on its own: which items, which imports and which rules of a macro are
  still used by anything, and whether a lint that is expected somewhere is found again.
- A new version is read with the attributes of the function. It sees the macros that were in scope where the first version
  stands, and only when they are expanded does it show whether it is more than a body behind a signature.
- A function that stays the same can still depend on where it stands, since `line!` and `column!` tell it. These places
  are noted while macros are expanded. A change that would move one of them to another line, or to another column, is not
  taken in.
- What the front end was told about files is noted: their texts, and where it looked for one and found none. As long as
  all of these answers are the same, so is the program.
- What is never taken back fills the memory. Once all new versions together are as much text as the program, and at least
  1 MiB, the next change builds everything and begins anew. By then the small builds have cost about as much as that.
- Messages belong to a build and not to a function, since each build shows all of them. For now only a program without any
  can have small builds.

**Of the graph**

- The graph of a function stands for itself. It names other functions by their symbols and holds nothing of what is inside
  of them. So the graph of one function can be made, run through the passes and compiled in memory that is there already.
- This ends when code of one function is put into another. Then the graph has to say who holds a copy of what, and these
  functions are made again as well.

**Of the program's file**

- Every call of a function goes to one address, which stays the same.
- There is free room behind the code: an eighth more, and 64 KiB at least. Code that has become longer goes there, and a
  jump at the old place leads to it. According to work on linkers that did this (doi:10.1145/114005.102804), with 24
  percent more room over 97 percent of all updates find a place, and between two builds code hardly grows
  (doi:10.1109/32.16603).
- What other programs read is renewed with the code: the table of names, and the mark that tells one program from another.
- The file is never written to in place, since somebody may be running it. A new one takes its place in one step.

## What it costs

The program has about 10,000 functions in one file of 3.1 MB, and becomes a program file of 1.8 MB. One number in one
function changes. Each figure is the best of 400 builds, on a machine that was busy with other work.

| Step | Time in µs |
|---|---|
| Reading the file that has changed, and finding what is different | 690 |
| Reading the function, resolving its names, lowering its syntax tree | 370 |
| Checking its types | 240 |
| Its graph, the passes, its machine code | 120 |
| Its lints | 80 |
| Following what is used | 20 |
| The list of files that the program depends on | 40 |
| Writing the program | 550 |

Together with what lies between them that is 2 ms of processor time, 1.4 million instructions of the compiler and 0.7
million of the system.

Half of the time still grows with the program, though slowly: the file is read and compared as a whole, and the program is
written as a whole. Both are bounded by how fast memory can be copied. Writing only what has changed, into a copy that
shares the rest with the old file, takes longer on XFS: at best 1.9 to 3.8 ms for a program of 3 MB instead of 0.2 to
0.6 ms, since the system first waits until the old file is on the disk. The whole program mostly never gets there,
because the next one takes its place within seconds.

The compiler holds 270 MB for this program, and no more after 300 builds. Getting ready for changes takes 80 ms once,
after the answer to the first build has been given. It is mostly for finding out who uses what.

## What leads to building everything

- a change outside of a function's braces, in two functions at once, or in another file as well
- a function with generic parameters, in an `impl` or a trait, or one that a macro has written
- a function with an attribute that says more than what the function is called, how it is built and which lints there are,
  such as `#[track_caller]`
- a body that has a closure, a type, a constant or another item in it, also one that a macro has put there
- a body that calls a macro whose result depends on more than its text, such as `line!`, `file!`, `env!` or `include!`
- another number of lines, or a longer or shorter one, in front of a place that says with `line!` or `column!` where it
  stands
- any warning or mistake in the program, before or after the change. What is said about the command line does not count,
  such as that debug information is missing
- an item, an import or a macro that nobody uses any more
- an `#[expect]` for the whole program, for a module around the function, or in the function itself
- unstable features and identifiers beyond ASCII, since these are checked for the program as a whole
- a changed library, or a file that has come or gone
- new versions that together are as much text as the program

Only the last is a matter of principle, since nothing known is ever taken back. The order in which the others should go:
messages about one function, methods, two or more functions at once, items inside of a function.

## What this is not yet

- One process serves one program, and somebody has to ask it. For real use it has to notice by itself that a file has
  changed, or be reached by every start of `ori`.
- There are no tables for debuggers yet, neither for lines nor for getting back to a caller. They have to be renewed by
  function, as the table of names is.
- A program that has been changed in this way is for working on it. One that is handed on is linked as a whole, so that the
  same source always gives the same bytes.
