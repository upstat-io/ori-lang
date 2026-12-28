//! Expands calls of `macro_rules!` macros side by side.
//!
//! Once it is known which macro a call means, what it turns into depends on the rules of the macro,
//! on the tokens in the call and on where it stands, and on nothing else. So many calls can be
//! expanded at the same time, and whatever others have to know of it is entered after that, in the
//! order of the calls.
//!
//! If there is anything to say about a call, it comes back without a result and leaves no trace.
//! Then it has to be expanded once more, by itself. So messages, and what becomes of a mistake, do
//! not depend on any of this.

use std::sync::Arc;

use rustc_ast::contents::Contents;
use rustc_ast::node_id::NodeNumbers;
use rustc_ast::tokenstream::TokenStream;
use rustc_data_structures::sync::par_map;
use rustc_hir::def::MacroKinds;
use rustc_session::parse::ParseSess;
use rustc_span::MetavarSpansOfCalls;

use crate::MacroRulesMacroExpander;
use crate::base::{SyntaxExtension, SyntaxExtensionKind};
use crate::expand::{AstFragment, AstFragmentKind, Invocation, InvocationKind};
use crate::mbe::macro_rules::CallSite;

/// So many numbers are kept free for the nodes of what a call turns into. If it has more of them,
/// the rest get theirs later.
const NUMBERS_FOR_A_CALL: u32 = 1 << 12;

/// A call whose macro is known.
pub(crate) struct ResolvedCall {
    pub(crate) invocation: Invocation,
    pub(crate) ext: Arc<SyntaxExtension>,
}

/// What a call turns into.
pub(crate) struct Expanded {
    pub(crate) fragment: AstFragment,
    /// What stands in the fragment.
    pub(crate) contents: Contents,
    /// The number of the rule that says so.
    pub(crate) rule: usize,
}

/// What the expansion of a call depends on.
struct Call<'a> {
    rules: &'a MacroRulesMacroExpander,
    tokens: &'a TokenStream,
    site: CallSite,
    kind: AstFragmentKind,
}

impl ResolvedCall {
    /// The macro, if this is a call that can be expanded beside others.
    pub(crate) fn rules(&self) -> Option<&MacroRulesMacroExpander> {
        match (&self.invocation.kind, &self.ext.kind) {
            (InvocationKind::Bang { .. }, SyntaxExtensionKind::MacroRules(rules)) => {
                Some(&**rules).filter(|rules| rules.kinds().contains(MacroKinds::BANG))
            }
            _ => None,
        }
    }

    fn call(&self) -> Option<Call<'_>> {
        let InvocationKind::Bang { mac, span } = &self.invocation.kind else { return None };
        Some(Call {
            rules: self.rules()?,
            tokens: &mac.args.tokens,
            site: CallSite::new(*span, &self.invocation.expansion_data),
            kind: self.invocation.fragment_kind,
        })
    }
}

/// Expands all of these calls, and gives a result for each of them that there is nothing to say
/// about.
pub(crate) fn expand(psess: &ParseSess, calls: &[ResolvedCall]) -> Vec<Option<Expanded>> {
    // All numbers are taken here, so that they do not depend on which call is expanded first.
    let calls = calls.iter().map(|call| {
        let first = psess.body_numbers.take(NUMBERS_FOR_A_CALL);
        (call.call(), first.map(|first| NodeNumbers::new(first, NUMBERS_FOR_A_CALL)))
    });
    let calls: Vec<_> = calls.collect();

    let metavar_spans = MetavarSpansOfCalls::new();
    let expanded: Vec<_> = par_map(calls, |(call, numbers)| {
        let call = call?;
        let notes = psess.part();
        let expand = || notes.dcx().in_silence(|| call.expand(&notes, numbers.as_ref()));
        let (expanded, spans) = metavar_spans.with_own(expand);
        Some((expanded?, notes, spans))
    });

    let (mut results, mut notes, mut spans) = (vec![], vec![], vec![]);
    for expanded in expanded {
        results.push(expanded.map(|(expanded, notes_of_call, spans_of_call)| {
            notes.push(notes_of_call);
            spans.push(spans_of_call);
            expanded
        }));
    }
    psess.add_parts(notes);
    metavar_spans.join(spans);
    results
}

impl Call<'_> {
    /// Expands the call, and gives these numbers to the nodes.
    fn expand(&self, psess: &ParseSess, numbers: Option<&NodeNumbers>) -> Option<Expanded> {
        let (mut parser, rule) = self.rules.apply(psess, self.tokens, self.site)?;
        if let Some(numbers) = numbers {
            parser = parser.numbered(numbers);
        }
        let fragment = parser.make(self.kind);
        let contents = match self.kind {
            AstFragmentKind::OptExpr
            | AstFragmentKind::Expr
            | AstFragmentKind::MethodReceiverExpr
            | AstFragmentKind::Stmts
            | AstFragmentKind::Ty
            | AstFragmentKind::Pat => parser.contents(),
            // The parser only says what stands in blocks, and nothing of this can stand there.
            _ => Contents::all(),
        };
        Some(Expanded { fragment, contents, rule })
    }
}
