# How to contribute

**Ori is an experimental project only.** Do not use it for real work.

## Something is wrong

Please [open an issue](https://github.com/upstat-io/ori-lang/issues/new/choose) if

- a program does something else when Ori has compiled it than with rustc,
- Ori takes a program that rustc refuses, or refuses one with a wrong reason,
- Ori crashes, or ends without a word.

A program that Ori refuses with `ori does not support ... yet` needs no issue. Those are the parts that
[are still to come](https://ori-lang.com/roadmap/).

A weakness that somebody could use against others belongs somewhere else: see [SECURITY.md](SECURITY.md).

## A question or an idea

These have their place in the [discussions](https://github.com/upstat-io/ori-lang/discussions).

## A change

Ori is developed in another repository. Every version comes from there as one commit, so no pull request is merged here. If
yours is taken, it is put in there, comes out with the next version, and is closed then with a word about where it went.

Before you write something large, please open an issue, so that nobody works in vain.

These are the tests, each in its folder. `examples` uses the `ori` that `cargo build --release` in `compiler` has made.

```sh
cargo test    # in compiler
cargo test    # in examples
```

The compiler's tests compare it with rustc, which needs `lld` for some of its options. They also have Lean check what is
proven about it. That needs [elan](https://github.com/leanprover/elan), which fetches the right version of Lean by itself. The
tests leave out one, which counts the processor's instructions. `cargo test -- --include-ignored` runs that too, where the
system lets everybody count them: `kernel.perf_event_paranoid` has to be 2 or lower.

Whatever you send in comes under the same two licences as Ori, MIT and Apache-2.0, without any further conditions.
