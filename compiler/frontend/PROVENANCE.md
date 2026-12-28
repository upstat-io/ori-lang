# Where this code comes from

The crates in this folder are rustc's own front end, taken from the official source release at a pinned version.

| | |
|---|---|
| Version | 1.99.1 (58cf8f9c3 2026-10-13) |
| Archive | <https://static.rust-lang.org/dist/rustc-1.99.1-src.tar.xz> |
| SHA-256 | `6451598a99e77f07571960f6b21d577399d3a30f33e80cbd2e3a4aae6535d265` |
| Licence | MIT or Apache-2.0, see `LICENSE-MIT`, `LICENSE-APACHE` and `COPYRIGHT` |

`../library/proc_macro` comes from the same archive, because `rustc_proc_macro` is built from it.

## What was left out

These crates were never copied, because they are the layers this project replaces:

- MIR and what runs on it: `rustc_mir_build`, `rustc_mir_dataflow`, `rustc_mir_transform`, `rustc_borrowck`,
  `rustc_const_eval`, `rustc_monomorphize`
- LLVM and the code generators: `rustc_llvm`, `rustc_codegen_llvm`, `rustc_codegen_ssa`, `rustc_codegen_gcc`,
  `rustc_codegen_cranelift`
- rustc's own drivers and tools: `rustc`, `rustc_driver`, `rustc_driver_impl`, `rustc_public`, `rustc_public_bridge`,
  `rustc_sanitizers`, `rustc_windows_rc`

`rustc_log`, which writes down what rustc notes about its own work, was copied and has been taken out again. Nothing used
it: the crates still say what they do through `tracing`, and nobody listens.

## What was put together anew

`rustc_fn_attrs` is no crate of rustc's. It holds the few parts of `rustc_codegen_ssa`, `rustc_const_eval` and
`rustc_mir_build` that the type checker asks for and that need neither MIR nor a code generator: what the attributes of a
function say, which processor features there are, the constant that a literal stands for, and how to find the metadata of
a compiled crate.

## What was changed

This folder began as an exact copy. Every change since then is this project's own. These are where rustc's part meets
ours:

| Change | Where |
|---|---|
| The folder is a workspace of its own, whose lints let this folder's warnings pass, and formatting is switched off. Which versions of other crates it is built with is up to the `Cargo.lock` of whoever uses it, so rustc's own is gone | `Cargo.toml`, `*/Cargo.toml`, `rustfmt.toml` |
| There is no code generator to ask. The driver says which kinds of crates it takes, and `rustc_fn_attrs` which processor features are on | `rustc_interface/src/`, `rustc_session/src/session.rs` |
| No MIR is built and checked. The driver calls `run_required_analyses`, checks bodies on the graph, and calls `analysis` | `rustc_interface/src/passes.rs` |
| The driver finds the folder with Rust's own libraries, and hands it in | `rustc_session/src/config.rs`, `options.rs`, `filesearch.rs` |
| The driver can ask which options were removed | `rustc_session/src/options.rs`, `OptionDesc::is_removed` |
| What several threads find in one step is shown from the top of the source to its end | `rustc_errors/src/lib.rs`, `DiagCtxt::in_order` |
| The driver can ask whether a message has been shown, and whether there has been nothing to say at all | `rustc_errors/src/lib.rs`, `DiagCtxt::has_printed`, `is_silent` |
| A step can be tried. If there is anything to say about it, that is forgotten, and the driver does it in another way | `rustc_errors/src/lib.rs`, `DiagCtxt::in_silence` |
| A new version of a function can come into a crate that has been compiled already. Every step is done by the function that does it for a whole crate | `rustc_interface/src/replace.rs`, and `passes.rs`, where some steps have become functions of their own; `rustc_resolve/src/replace.rs`, `late.rs`, `lib.rs`, which notes who uses an import if somebody wants to know, `macros.rs`, which notes who calls which macro, and `build_reduced_graph.rs`, which notes the macros that a function can see; `rustc_ast_lowering/src/lib.rs`, `lower_late_item`; `rustc_middle/src/ty/context.rs`, `TyCtxt::feed_lowered`; `rustc_middle/src/queries.rs`, `resolver_for_lowering_raw`; `rustc_data_structures/src/sync/vec.rs`, `AppendOnlyIndexVec::len` |
| The driver says when nothing can be defined any more | `rustc_interface/src/passes.rs`, `run_required_analyses` |
| The driver can ask what a single item uses, and what counts as used in any case | `rustc_passes/src/dead.rs`, `used_by`, `live_by_themselves` |
| Nobody can add lints while the compiler runs, and those that rustc's own developers use on rustc are gone. So the lints of a build are known when ori is built | `rustc_lint/src/`: `context.rs`, `early.rs`, `late.rs`, `lib.rs`, `passes.rs`; `rustc_interface/src/interface.rs`, `Config`; `rustc_session/src/session.rs` |
| Steps that look at one item after another do so on all threads, in parts of 32: the lowering to HIR, the late lints of a module, and the check of private names | `rustc_ast_lowering/src/lib.rs`, `lower_crate`; `rustc_lint/src/late.rs`, `late_lint_mod`; `rustc_privacy/src/lib.rs`, `check_mod_privacy` |
| What a path of a single name means is noted once, for the path, and not again for its only segment | `rustc_resolve/src/late.rs`, `smart_resolve_path_fragment`; `rustc_ast_lowering/src/path.rs`, `lower_path_segment` |
| The types of a function's nodes lie in a row, by the number of the node | `rustc_middle/src/ty/typeck_results.rs`, `TypeckResults::node_types` |
| A long file is split into tokens in parts, side by side | `rustc_parse/src/lexer/parts.rs`; `rustc_lexer/src/lib.rs`, `Cursor::skip` |
| All token groups that are still open share one list, and a group's own list has just the room that it needs | `rustc_parse/src/lexer/tokentrees.rs` |
| The bodies of functions are parsed side by side, and the parser gives their nodes their numbers | `rustc_parse/src/parser/bodies.rs`; `rustc_ast/src/node_id.rs`, `ParsedNumbers`, `NodeNumbers`, `NodeId::is_unsettled`; `rustc_session/src/parse.rs`, `ParseSess::part`, what a part of a file notes |
| The parser forgets the tokens that it has captured for a piece of the source once that piece is done | `rustc_parse/src/parser/attr_wrapper.rs`, `forget_captured` |
| Calls of `macro_rules!` macros are expanded side by side, once it is known which macro each of them means | `rustc_expand/src/side_by_side.rs`, `expand.rs`, `mbe/macro_rules.rs`, `CallSite`; `rustc_resolve/src/macros.rs`; `rustc_span/src/lib.rs`, `MetavarSpansOfCalls` |
| The names in a function body are resolved all at once: each is looked up once, and what it means is noted once | `rustc_resolve/src/late/bodies.rs`, `late/bodies/`; `rustc_middle/src/ty/names.rs`, which `rustc_ast_lowering/src/lib.rs` asks |

## Short ways

Where most programs need only a small part of what a step can do, a short way for that part stands in front of it. The
long way is still there for everything else. Both give the same results and the same messages.

| Short way | Where | Compared with rustc by | What it saves |
|---|---|---|---|
| Operators on numbers, `bool` and `char` do without the traits behind them | `rustc_hir_typeck/src/plain.rs`, which `op.rs` asks first. `typeck_root_ctxt.rs` keeps what it has seen, and `writeback.rs` has nothing to take back | `ori_driver/tests/operators.rs`, `deep.rs` | 30 % of all instructions for the large benchmark program. The cost of operators inside of each other grows with their number and not with its square |
| Two types that are the same one are not unified | `rustc_hir_typeck/src/demand.rs`, `demand_suptype` | `ori_driver/tests/operators.rs` | Counted with the operators |
| A block looks for the function around it only if it is that function's own | `rustc_hir_typeck/src/fn_ctxt/checks.rs`, `check_expr_block` | `ori_driver/tests/mistakes.rs` | A walk through everything that lies around each block |
| A node without attributes changes no lint level | `rustc_lint/src/levels.rs`, `LintLevelsBuilder::push` | `ori_driver/tests/mistakes.rs`, `options.rs` | 1 % of all instructions for the large benchmark program |
| The syntax is searched for lints before macros are expanded only if somebody asks for one of those lints. None of them is on by itself | `rustc_lint/src/early.rs`, `has_lints_before_expansion` | `ori_driver/tests/mistakes.rs` | One of the two walks through the whole syntax |
| Types that are built into the language are private to nobody | `rustc_privacy/src/lib.rs`, `check_ty` | `ori_driver/tests/mistakes.rs` | A look at everything that each expression's type is made of |
| A name of nothing but ASCII letters is its own normal form | `rustc_parse/src/lexer/mod.rs`, `nfc_normalize` | `ori_driver/tests/mistakes.rs` | A second look at every letter of every name |
| Names, whole numbers, marks and single characters, all of them ASCII, are told by a few bytes | `rustc_parse/src/lexer/plain.rs`. Builds with debug assertions go both ways and compare every token | `ori_driver/tests/mistakes.rs`, `programs.rs` | Counted with the parts of a file |
| Each block of the syntax and each body of the HIR says which kinds of nodes it holds, and a walk passes by those that hold nothing it looks for | `rustc_ast/src/contents.rs`, `rustc_hir/src/contents.rs`, and `LOOKS_FOR` in `rustc_ast/src/visit.rs`, `mut_visit.rs`, `rustc_hir/src/intravisit.rs` and in the visitors. Builds with debug assertions count again what each block holds | `ori_driver/tests/mistakes.rs`, `programs.rs` | Most of the time that about thirty walks took |
| The lints on the syntax tree pass by a block that holds nothing they speak about. Lints that were put aside for nodes in such blocks are brought up by a walk of their own, unless nobody hears of them | `rustc_lint/src/early.rs`, `EarlyLintPass::LOOKS_FOR` in `passes.rs` | `ori_driver/tests/mistakes.rs`, `options.rs` | Counted with the walks |
| A file's hash is worked out for whoever asks. Only metadata and debug information need it | `rustc_span/src/lib.rs`, `LazySourceFileHash`, `source_map.rs` | `rustc_span/src/source_map/tests.rs` | One look at every byte of the source |
