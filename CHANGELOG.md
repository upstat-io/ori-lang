# Changelog

What each version of Ori has brought, the newest first.

## 0.1.0 (2026-12-28)

**Experimental.** Ori is an experimental project only. Do not use it for real work.

**What works.** Ori uses the front end of rustc 1.99.1 and compiles Rust to programs for x86-64 Linux through a graph of its own, without MIR and without LLVM. A program can use:

- functions, including `extern "C"` ones, recursion, and methods and traits without generics
- 8-bit to 64-bit integers, `bool` and `char`, with all their operators and casts, and the `()` and `!` types
- variables, `if`, `loop`, `while`, blocks, labels, `break` with a value, `continue` and `return`
- `macro_rules!`, modules, `cfg`, and functions from C libraries
- raw pointers, but only to pass them between functions
- every edition of Rust, by default 2015, as in rustc

Ori reports syntax errors, unresolved names, type errors, uses of uninitialized variables, second assignments to immutable variables, calls that need `unsafe`, and most of what rustc warns about, with the same wording, error codes and locations as rustc. A few things differ on purpose:

- Messages are printed in source order, syntax errors first, no matter how many threads are running.
- If an uninitialized variable is used more than once, Ori reports the first use in the source, while rustc sometimes reports a later one. Where no path initializes the variable, Ori says "isn't initialized on any path leading to this point". rustc sometimes says only "isn't initialized" there, or "possibly-uninitialized". And if several assignments could be the first one, the two may point to different ones.
- An `#[expect]` for a lint that Ori doesn't have yet is ignored.

**What it needs.** x86-64 Linux with glibc 2.34 or newer, and the libraries of Rust 1.99.1, which `rustup toolchain install 1.99.1 --profile minimal` installs. Ori looks for them in `../lib`, relative to its own folder, as rustc does, and then where rustup puts them. `--sysroot` names another place.

**Linking.** Ori links simple programs by itself. For anything else, such as a library of your own or an extra linker argument, it calls `cc`, as rustc does, but with the system's linker instead of the LLD that ships with rustc. So the wording of linker errors can differ.

**Building Ori.** In the folder `compiler`, `cargo build --release` builds Ori as `target/release/ori`. `cargo run -p ori_dist -- <file>` builds a faster one and writes it to that file. This command builds Ori twice, the second time optimized with a profile of the first (PGO). The downloads are built this way.

**How to call Ori.** Like rustc: Ori takes the same options, a program on standard input, arguments from a file, `--explain` and `-vV`. Ori refuses every option that it doesn't support yet, and says which one that is. Options that only affect speed, size or debug info are accepted and do nothing. `ori -C help` says which ones those are, and so does `ori -Z help` with `RUSTC_BOOTSTRAP=1` in the environment. Without that variable, Ori refuses unstable options, as rustc does.

For now, a failed runtime check (an overflow, a division by zero, a shift by too many bits) aborts the program without a message, and you have to opt in to that:

    RUSTC_BOOTSTRAP=1 ori --edition 2024 -Z unstable-options -C panic=immediate-abort -o program program.rs

The program doesn't use `std`. Execution starts at C's `main`, and printing goes through functions of the C library:

    #![no_std]
    #![no_main]

    #[link(name = "c")]
    unsafe extern "C" {
        safe fn putchar(character: i32) -> i32;
    }

    #[unsafe(no_mangle)]
    extern "C" fn main() -> i32 {
        let mut letter = 'a';
        while letter <= 'e' {
            putchar(letter as i32);
            letter = (letter as u8 + 1) as char;
        }
        putchar('\n' as i32);
        0
    }

The block with `#[link(name = "c")]` has to be there even if the program calls nothing from it, because the startup code that runs before `main` comes from that library. To compile the same program with rustc, you need `-C panic=abort` and a `#[panic_handler]`, because the `core` that ships with rustc doesn't support `immediate-abort`. Without `-O`, rustc also needs an empty function named `rust_eh_personality`. Ori needs neither, because nothing would ever call them. If C code unwinds or ends a thread with `pthread_exit`, no cleanup runs beyond the first function compiled by Ori.

**A compiler that keeps running.** With the unstable option `--stay`, Ori doesn't exit after a build. Like every unstable option, it needs `RUSTC_BOOTSTRAP=1` in the environment and `-Z unstable-options`. It builds again for every line on its standard input, and answers each time with one line about what it has built. After a change inside the body of one function, it rebuilds only that function. The benchmarks don't measure this yet. [`compiler/design/staying.md`](https://github.com/upstat-io/ori-lang/blob/main/compiler/design/staying.md) says how it works and what each step costs. Ori rebuilds everything after a change to a method, a generic function or a `const fn`, to a function generated by a macro, or to one that contains a closure or an item of its own. The same goes for changes to two functions at once, for a change that moves a `line!()` or `column!()`, for any change outside of a function body, for source code with non-ASCII identifiers or Windows line endings, and for any program with a warning. The programs it writes are at least 64 KB larger, because they keep free space behind the code for functions that grow. This is a prototype, and no build tool uses it yet.

**What does not work yet.** If a language feature is missing, Ori stops with an error that points at the code that needs it. Above all, these are missing:

- `std`, `fn main`, and functions from other crates. That includes `core`, so methods such as `wrapping_add` are missing, too
- structs, enums, unions, tuples, arrays, references, lifetimes, closures, generics, strings, statics, and constants
- 128-bit integers, floating-point numbers, function pointers, and reading or writing through raw pointers
- `panic!`, `assert!`, and panics with a message
- variadic C functions, such as `printf`
- default methods in traits, and comparing `()` values
- `match`, `for`, `if let`
- ranges, `async`, and `impl Trait` in return position
- libraries, Cargo, and other targets
- borrow checking. Still, no program with a borrow error gets through today. Ori checks the code of every function, even one that nothing calls, and rejects whatever such an error needs, such as references, closures, generics, and values of your own types

And there are things that Ori doesn't tell you with an error:

- Arithmetic that always fails, such as `255u8 + 1`, compiles and aborts at run time, while rustc rejects it.
- `-O` only turns off overflow checks. Ori has no optimizer yet.
- `-C incremental` does nothing, so every build starts from scratch.
- `-g` gives you a warning, but no debug info.
- Backtraces stop at the first function compiled by Ori, because there are no unwind tables.
- A few lints never report anything. `ori -W help` lists them at the end.
- An unsupported feature causes no error if it only appears in a declaration, such as a `struct` that is never used. In the body of a function, it always causes one, even if nothing calls that function.

**What was measured**, on a laptop with 4 cores: Ori against rustc 1.99.1 in its official build, both called without Cargo. Ori's front end comes from that version. All programs are our own. The small ones solve tasks on Rosetta Code whose names start with A to E, without `std`, and about 200 lines of each are a module that all of them share. A script made the large one by repeating the small ones, with different constants in each copy. Clean builds:

| | Ori, debug mode | rustc, debug mode | rustc, release mode |
|---|---|---|---|
| 166 small programs, median | 8.1 ms | 34 ms, 4.2 times as long | 48 ms |
| a program of 104,468 lines | 921 ms | 4.73 s, 5.1 times as long | 7.58 s |

In release mode, rustc optimizes, and Ori doesn't yet. This is where the time goes for a small program. Each figure is the median of all 166, so they only roughly add up to the times above:

| | Ori, debug mode | rustc, debug mode |
|---|---|---|
| reading the source | 0.22 ms | 0.27 ms |
| macros and names | 1.9 ms | 1.9 ms |
| type checking | 1.2 ms | 3.6 ms |
| borrow checking | not done yet | 3.0 ms |
| other checks and lints | 0.63 ms | 0.69 ms |
| code generation | 0.67 ms | 3.3 ms |
| linking | 0.27 ms | 11 ms |
| everything else | 3.2 ms | 10 ms |

“Everything else” includes starting the compiler, which takes 0.80 ms with Ori and 5.9 ms with rustc. Linking is fast because Ori writes the executable itself, while rustc runs `cc`, which runs a linker.

- rustc checks borrows, and Ori doesn't yet. In debug mode, that step takes rustc 3.0 ms for a small program and 1.28 s for the large one. Even without it, rustc would take 3.8 times as long as Ori for the small programs, and 3.7 times as long for the large one.
- For the large program, Ori checks types on several threads, and rustc on one, as it does by default. So the difference in CPU time is smaller: 2.44 s with Ori and 6.43 s with rustc in debug mode, which is 2.6 times as much.
- After a small change to the large program, Ori builds all of it again, which takes 910 ms. rustc reuses most of its last build and takes 1.44 s in debug mode.
- The programs run slower than those that rustc optimizes, the large one as well as most of the small ones. In release mode, the large one takes 214 ms to run with rustc and 611 ms with Ori, 2.9 times as long. In debug mode, it takes 867 ms with rustc and 658 ms with Ori.
- A small program is 4.1 KB in size, and compiling it takes 34.1 MB of memory. With rustc in debug mode, but without debug info, it is 12 KB and 86.1 MB.
- In one known case, Ori compiles more slowly than rustc. This happens in a function with hundreds of variables and a long chain of `else if` branches that change them. Ori's work grows with the number of variables times the number of branches.
- The Ori that was measured was built with PGO, like the downloads. The plain build takes 1.5 times as long as the measured one to compile a small program and 1.3 times as long for the large one, and needs 52 MB of memory for a small one instead of 34.1 MB (measured separately, with the same programs on the same laptop: medians of 3 builds, and of 5 for the large program).

All figures, and how they were measured: [ori-lang.com/speed](https://ori-lang.com/speed/#figures)
