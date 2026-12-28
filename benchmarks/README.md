# Benchmarks

This measures Ori against rustc: how long a build takes, what it needs of the machine, and how fast and how large the
program is that comes out. The results are on [ori-lang.com/speed](https://ori-lang.com/speed/).

## What is built

The tasks are those of [Rosetta Code](https://rosettacode.org) whose names begin with A to E.

- `own` holds programs for 166 of them. They use only what Ori can do already, and each prints what its task asks for.
- One more program has about 100,000 lines. The runner makes it out of all the others: it repeats them, with other numbers in
  every copy, so that no function is there twice.
- `published` is the place for 441 Rust programs that people have published there. They are not in this repository, since
  their licence, which lies in that folder, asks for more than ours. `cargo run --release -- import` fetches them, and has to be
  the first thing that you do here. Ori can build none of them yet, so they only show what is missing.

## What is measured

Tables say it, and a new row in one of them needs no code.

| File | What it says |
|---|---|
| `builds.toml` | The two compilers, the flags of every build, which one of rustc's each of Ori's is compared with, and rustc with Cranelift and with more threads beside them |
| `metrics.toml` | Every figure and how it is taken, and the steps of a build |
| `settings.toml` | How often everything is measured, and what a compiler or a program may use meanwhile |
| `tasks.toml` | The tasks, with their addresses |
| `published/tried.toml` | What rustc makes of the published programs: which edition each needs, and why some cannot be compared |

A program counts only if it does the same as with rustc, by what it prints and how it ends. One that Ori cannot build yet has
no figures at all. What one of the two compilers leaves out stands beside the figures, in `note` of its build, and has to
change with the compiler.

## A complete run

It needs the Rust nightly with Cranelift that `builds.toml` names, which also says how to install it. It needs x86-64 Linux, a C
compiler, `bwrap`, in whose sandbox every program runs, and a system that lets everybody count the
instructions of their own programs (`kernel.perf_event_paranoid` of 2 or less). All commands are for this folder. The times are
those of a machine with 32 processors that others use as well, and the measuring itself was done on a laptop with 4.

1. **Build the ori that people get**, in `../compiler`: `cargo run --locked -p ori_dist -- <file>`. It is built twice, the second
   time by what the first one did most, and that takes one to one and a half hours. Take it from a commit, in a copy of its own
   with a build folder of its own. A plain `cargo build --release` gives another ori, which takes 1.45 times as long for a small
   program, so its figures cannot be set against those of earlier runs.
2. **See that nothing differs**: `cargo run --release -- check --ori <file>` builds and runs all programs with it and with rustc.
   Nothing is measured, so the machine may be busy. It takes 9 minutes. The last lines count what is possible, what is not yet,
   and what has no reference. If a program differs, the ori is wrong, and there is nothing to measure.
3. **Measure**: `cargo run --release -- run --ori <file> --commit <commit> --out <records>`. That takes about half an hour. It has
   to be a machine on which nobody builds or tests meanwhile, or the times say nothing. Without `--ori` and `--commit`, the
   runner builds the ori of the newest commit itself, as in the first step.
   - `--on <host>` measures on another machine through one `ssh` connection. Both machines need `tar` and the same Rust
     releases in the same places. The runner locks the folder `ori-lang-test` there before sending anything. It removes
     the folder only after saving the records here. If the connection breaks, the next run fetches them first.
   - Whoever else measures there holds a lock on `measuring.lock` in the folder `$XDG_RUNTIME_DIR`. The run does the same, and
     lets all others who wait have their turn every ten minutes. So with others it takes longer.
   - A run that is cut short leaves its records of all programs before its last turn, and says that it is not a complete one.
     Records recovered from another machine go beside the new run's file, with the time of the earlier run in their name.
   - Some words behind `run` or `check` name programs, such as `run digit-fifth-powers`. Such a run says that it is not a
     complete one.
4. **Read it**: `cargo run --release -- report <records>` says how many times faster ori is than rustc, for every program, for
   the middle of all of them, and for the large one.

What the records hold is described in `src/records.rs`. They are lines of JSON.

## What to look at afterwards

Set the run beside the one before it.

- **No program is lost.** As many are possible as before, or more.
- **The machine was as quiet as before.** The run says which share of the processors was busy with something else. Under 0.1 is
  quiet. rustc has not changed, so its own figures show how far two runs differ by themselves: up to 4 percent in the times, in
  the middle of all programs, and nothing in instructions and sizes.
- **Instructions and sizes decide**, and the times confirm it, since the first come out the same every time. Look at the time on
  the clock, the processor time and the memory next.
- **The steps add up** to the time of the whole build.
- **Every figure of ori that got worse has a cause**, and is not reported without it. If a program takes more cycles with the
  same instructions, its loops may only lie elsewhere: move them by a few bytes, for example with a call of an empty function
  in front, and see whether the difference goes away. On some processors that is up to 1.48 times.
- **What is said elsewhere still holds**: the notes in `builds.toml`, and every text that names a figure.

## Changing something

`cargo test` runs the runner on compilers that only stand in for ori, and takes about four minutes. There is one that gives wrong
programs, one that refuses, one that hangs and one that crashes, and each has to come out as what it is. A new figure or a new
state needs a test of that kind.

Programs that others have written run in the sandbox only: without a network, without the home folder, and with limits on time,
memory, processes and files.
