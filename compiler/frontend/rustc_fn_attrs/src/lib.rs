//! Front-end facts that rustc keeps in its code generation and MIR crates.
//!
//! The type checker asks for these, yet none of them needs MIR or a code generator: what a function's attributes say,
//! which target features exist and are enabled, the constant a literal stands for, and how to find the metadata of a
//! crate that is already compiled. The code comes from `rustc_codegen_ssa`, `rustc_const_eval` and `rustc_mir_build`.

#![feature(deref_patterns)]

use rustc_data_structures::unord::UnordSet;
use rustc_middle::util::Providers;
use rustc_session::Session;
use rustc_span::Symbol;
use rustc_target::spec::Arch;

mod codegen_attrs;
mod diagnostics;
mod fn_queries;
mod lit_to_const;
mod metadata_loader;
mod target_features;

pub use metadata_loader::DefaultMetadataLoader;

/// The target features that are on for this session: the ones that every processor of the target has, changed by
/// `-C target-feature`.
pub fn enabled_target_features(sess: &Session) -> UnordSet<Symbol> {
    let required = sess.target.abi_required_features().required;
    // The ABI has no use for it, but it has been there since the first of these processors.
    let has_fxsr = sess.target.arch == Arch::X86_64;
    target_features::internal_target_features::<0>(
        sess,
        |_feature| Default::default(),
        |feature| required.contains(&feature) || (has_fxsr && feature == "fxsr"),
    )
}

pub fn provide(providers: &mut Providers) {
    codegen_attrs::provide(&mut providers.queries);
    target_features::provide(&mut providers.queries);
    fn_queries::provide(&mut providers.queries);
    providers.queries.lit_to_const = lit_to_const::lit_to_const;
    providers.queries.global_backend_features = |_tcx, ()| vec![];
}
