//! Places in the source, as the graph keeps them.

use std::sync::Arc;

use ori_graph::{Builder, Span as Place, Text};
use rustc_data_structures::fx::{FxHashMap, FxIndexSet};
use rustc_middle::ty::TyCtxt;
use rustc_span::hygiene::ExpnKind;
use rustc_span::{BytePos, SourceFile, Span, SyntaxContext};

/// The places that the graph of a function names.
#[derive(Default)]
pub struct Places {
    /// For each place in the graph's table, the front end's name for it.
    pub spans: FxIndexSet<Span>,
    /// Where the macros were called that wrote code of the function. Few calls write many places.
    calls: FxHashMap<SyntaxContext, Option<Span>>,
    /// The file that the last place was in. The next one is almost always in the same.
    file: Option<File>,
}

struct File {
    source: Arc<SourceFile>,
    name: String,
    /// The name in the graph that is being built.
    text: Option<Text>,
}

impl Places {
    /// Forgets the places of a function. The next one is likely to be in the same file.
    pub fn restart(&mut self) {
        self.spans.clear();
        self.calls.clear();
        if let Some(file) = &mut self.file {
            file.text = None;
        }
    }

    pub fn place(&mut self, tcx: TyCtxt<'_>, builder: &mut Builder, span: Span) -> Place {
        if span.is_dummy() {
            return Place::NONE;
        }
        let context = span.ctxt();
        let origin = match *self.calls.entry(context).or_insert_with(|| macro_call(context)) {
            // The place of the macro is a row of its own, which comes first.
            Some(_) if let Some(known) = self.spans.get_index_of(&span) => return Place::from(known),
            Some(call) => self.place(tcx, builder, call),
            None => Place::NONE,
        };
        let (at, is_new) = self.spans.insert_full(span);
        if !is_new {
            return Place::from(at);
        }
        let (lo, hi) = (span.lo(), span.hi());
        let file = self.file(tcx, lo);
        let text = *file.text.get_or_insert_with(|| builder.text(&file.name));
        let lo = file.source.original_relative_byte_pos(lo);
        let hi = file.source.original_relative_byte_pos(hi);
        builder.span(text, lo.0, hi.0, origin)
    }

    fn file(&mut self, tcx: TyCtxt<'_>, at: BytePos) -> &mut File {
        if self.file.as_ref().is_none_or(|file| !file.source.contains(at)) {
            let source = tcx.sess.source_map().lookup_source_file(at);
            let name = source.name.prefer_remapped_unconditionally().to_string();
            self.file = Some(File { source, name, text: None });
        }
        self.file.as_mut().expect("it has just been looked up")
    }
}

/// Where the macro was called that wrote the code in this context. Code that only the compiler rewrote has been written
/// where it is.
fn macro_call(context: SyntaxContext) -> Option<Span> {
    if context.is_root() {
        return None;
    }
    let expansion = context.outer_expn_data();
    match expansion.kind {
        ExpnKind::Desugaring(_) => macro_call(expansion.call_site.ctxt()),
        _ => Some(expansion.call_site),
    }
}
