//! What is said when ori itself fails.

use std::io;
use std::panic;

use rustc_errors::annotate_snippet_emitter_writer::AnnotateSnippetEmitter;
use rustc_errors::emitter::stderr_destination;
use rustc_errors::{ColorConfig, DelayedBugPanic, DiagCtxt};
use rustc_interface::interface::try_print_query_stack;
use rustc_session::config::host_tuple;

use crate::questions;

/// Makes every panic say whose mistake it is, in which version, and what the compiler was doing.
pub fn explain() {
    let show = panic::take_hook();
    panic::set_hook(Box::new(move |crash| {
        // Two threads that fail at once do not write in between each other.
        let _alone = io::stderr().lock();
        // This kind has said what it is about, and where, before.
        if !crash.payload().is::<DelayedBugPanic>() {
            show(crash);
            eprintln!();
        }
        // The one of the session may be what has failed.
        let messages = DiagCtxt::new(Box::new(AnnotateSnippetEmitter::new(stderr_destination(ColorConfig::Auto))));
        let messages = messages.handle();
        messages.err("this is a mistake in ori, not in the program that it was given");
        messages.note(format!("{} on {}", questions::version(false).trim_end(), host_tuple()));
        try_print_query_stack(messages, None, None);
    }));
}
