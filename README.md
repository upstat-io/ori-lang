# Ori

> [!WARNING]
> **Ori is an experimental project only.** Do not use it for real work, and let nothing depend on a program that it has
> compiled. It compiles only a small part of Rust, and anything about it may change from one version to the next.

Ori compiles Rust. It reads a program with rustc's own front end, turns every function into one graph, and writes x86-64
machine code straight from that graph, without MIR and without LLVM.

If a language feature is missing, Ori stops with an error that points at the code that needs it. The website
shows

- [which programs it compiles today](https://ori-lang.com/examples/), and what it says to others,
- [how it works](https://ori-lang.com/how-it-works/),
- [how fast it is](https://ori-lang.com/speed/), and how that was measured,
- [what comes next](https://ori-lang.com/roadmap/).

## Try it

Ori runs on x86-64 Linux with glibc 2.34 or newer. It needs the libraries of Rust 1.99.1, which
[rustup](https://rustup.rs) gets for you:

```sh
rustup toolchain install 1.99.1 --profile minimal
curl -fsSL https://ori-lang.com/install.sh | sh
```

[The script](https://ori-lang.com/install.sh) loads the newest release from here, compares its checksum, and puts the
program `ori` into `~/.local/bin`. It changes nothing else.

Put this into a file `letters.rs`:

```rust
#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {
    safe fn putchar(c: i32) -> i32;
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut c = 'a';
    while c <= 'e' {
        putchar(c as i32);
        c = (c as u8 + 1) as char;
    }
    putchar('\n' as i32);
    0
}
```

Then these two lines compile it and print `abcde`:

```sh
RUSTC_BOOTSTRAP=1 ori --edition 2024 -Z unstable-options -C panic=immediate-abort letters.rs
./letters
```

[Try Ori](https://ori-lang.com/try/) says why the command is this long, and what to expect of a program of your own.

## Build it from the source

```sh
git clone --depth 1 https://github.com/upstat-io/ori-lang
cd ori-lang/compiler
cargo build --release
```

That needs rustup, a C compiler and `make`. The first time it takes a while, since rustc's front end is built along with
it. `ori` then lies in `target/release`. The tests run with `cargo test` in the same folder, and
[CONTRIBUTING.md](CONTRIBUTING.md) says what they need.

## What is where

| Folder | What it holds |
|---|---|
| `compiler` | The compiler. The crates that begin with `ori_` are Ori's own |
| `compiler/frontend` | rustc's front end. `PROVENANCE.md` says where it comes from and what was changed |
| `compiler/proofs` | What is proven in Lean about parts of the compiler. Tests hold its definitions against the Rust code |
| `compiler/design` | Why some things are built as they are |
| `examples` | Small programs that show what Ori can do. A test compiles and runs each of them with Ori and with rustc |
| `benchmarks` | What measures Ori against rustc |
| `release` | What makes the files of a release |

Every version is one commit. [CONTRIBUTING.md](CONTRIBUTING.md) says how to report a mistake or send in a change.

## The old Ori

Until version 0.1.0 came out, Ori was a programming language of its own, which shares nothing with this compiler but the
name. [The old Ori](https://ori-lang.com/old-ori/) says what became of it. Its code is on the branch `old_ori`.

## Licence

Ori has the same licences as Rust: [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), whichever suits you.

Ori is an independent project. It is not connected with the Rust project or the Rust Foundation.
