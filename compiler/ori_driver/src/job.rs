//! What the command line asks to have compiled.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use rustc_interface::Config;
use rustc_session::config::{Input, Options, OutFileName};
use rustc_session::getopts::Matches;

use crate::missing;
use crate::sources::Sources;

static USING_INTERNAL_FEATURES: AtomicBool = AtomicBool::new(false);

/// A crate, and how it is to be compiled. The same job can be done more than once.
pub struct Job {
    pub matches: Matches,
    pub options: Options,
    pub program: Option<Input>,
    /// The folder that holds Rust's own libraries, or else the places where it was looked for.
    pub libraries: Result<PathBuf, Vec<PathBuf>>,
    /// Whether the compiler stays after the build and waits for the next one.
    pub stays: bool,
}

impl Job {
    /// What the front end has to know. It gets the files of the crate from `sources`.
    pub fn config(&self, sources: Sources) -> Config {
        Config {
            opts: self.options.clone(),
            crate_cfg: self.matches.opt_strs("cfg"),
            crate_check_cfg: self.matches.opt_strs("check-cfg"),
            input: self.program.clone().unwrap_or(Input::File(PathBuf::new())),
            output_dir: self.matches.opt_str("out-dir").map(PathBuf::from),
            output_file: self.matches.opt_str("o").map(|name| match name.as_str() {
                "-" => OutFileName::Stdout,
                name => OutFileName::Real(name.into()),
            }),
            ice_file: None,
            file_loader: Some(Box::new(sources)),
            lint_caps: Default::default(),
            psess_created: None,
            track_state: None,
            override_queries: Some(|_, providers| missing::provide(providers)),
            extra_symbols: Vec::new(),
            using_internal_features: &USING_INTERNAL_FEATURES,
        }
    }
}
