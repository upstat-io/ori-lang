//! The way of a function from what the front end knows about it to its machine code.
//!
//! A [`Worker`] goes this way with one function after another, always in the same memory. Nothing stays of a function but
//! what comes out at the end: its machine code, and its graph if somebody wants to see that.
//!
//! The functions of a crate are compiled on all cores, in parts of a few that follow each other in the source. The parts
//! are put together in the same order, so the number of cores makes no difference to the result.

use ori_check::Variables;
use ori_graph::{Checker, GraphRef, Item, ItemKind, Module};
use ori_link::Functions;
use ori_lower::{Call, Lowered, Lowering, check_constness, check_safety};
use ori_passes::{Sequence, USUAL};
use ori_x64::Generator;
use rustc_data_structures::sync::{IntoDynSyncSend, Lock, par_map};
use rustc_hir::OpaqueTyOrigin;
use rustc_middle::bug;
use rustc_middle::ty::TyCtxt;
use rustc_middle::ty::print::with_no_trimmed_paths;
use rustc_session::Session;
use rustc_span::Span;
use rustc_span::def_id::LocalDefId;

use crate::report;

/// How many functions make a part. Fewer would cost more in handing them out, and with more of them some cores would
/// have nothing left to do long before the others.
const PART: usize = 32;

/// The names of the passes that each function goes through. The command line can leave out the usual ones, and add others
/// behind them.
pub fn passes(sess: &Session) -> Vec<&str> {
    let usual = if sess.opts.cg.no_prepopulate_passes { &[] } else { USUAL };
    usual.iter().copied().chain(sess.opts.cg.passes.iter().map(String::as_str)).collect()
}

/// What somebody wants of the functions of a crate besides that they are checked.
#[derive(Clone, Copy)]
pub enum Wanted {
    Nothing,
    Code,
    /// The graphs that the code is made from as well.
    CodeAndGraphs,
}

/// What has been made of the functions of a crate, or of a part of it.
#[derive(Default)]
pub struct Made {
    pub functions: Functions,
    pub graphs: Module,
}

/// Checks everything in the crate that runs, and makes what is wanted of its functions, part by part. All of that is
/// for nothing if there is a mistake in the crate.
pub fn functions(tcx: TyCtxt<'_>, wanted: Wanted) -> Vec<Made> {
    match tcx.entry_fn(()) {
        Some((main, _)) => report::rust_main(tcx, main),
        None => report::other_crates(tcx),
    }
    let is_right = || tcx.dcx().has_errors().is_none();
    let has_names = is_right() && !hides_types(tcx);
    let bodies: Vec<LocalDefId> = tcx.hir_body_owners().collect();
    // Whoever begins with a part takes one of these, so that there are never more of them than parts at the same time.
    let idle = Lock::new(vec![]);
    let made = par_map(bodies.chunks(PART), |bodies| {
        let worker = idle.lock().pop();
        let mut worker = worker.unwrap_or_else(|| Worker::new(tcx.sess, has_names));
        let wanted = if has_names && is_right() { wanted } else { Wanted::Nothing };
        let mut made = Made::default();
        bodies.iter().for_each(|body| worker.make(tcx, *body, wanted, &mut made));
        idle.lock().push(worker);
        made
    });
    assert!(has_names || !is_right(), "functions without names are for nothing but finding mistakes");
    made
}

/// Whether a type has a name and only the body of a function tells what it is. Such a function is refused, so whatever
/// is implemented for the type has no name for the linker.
fn hides_types(tcx: TyCtxt<'_>) -> bool {
    let has_name = |hidden| matches!(tcx.local_opaque_ty_origin(hidden), OpaqueTyOrigin::TyAlias { .. });
    tcx.hir_crate_items(()).opaques().any(has_name)
}

impl Made {
    /// Puts the parts of a crate together. Two functions that the linker could not tell apart are a mistake.
    pub fn together(tcx: TyCtxt<'_>, parts: Vec<Made>) -> Made {
        let mut parts = parts.into_iter();
        let mut whole = parts.next().unwrap_or_default();
        for part in parts {
            whole.functions.append(&part.functions);
            whole.graphs.append(&part.graphs.view());
        }
        if let Some(symbol) = whole.functions.ambiguous() {
            report::same_symbol(tcx, symbol);
        }
        whole
    }
}

/// Compiles functions, one after another in the same memory.
pub struct Worker<'tcx> {
    graphs: Graphs<'tcx>,
    /// The front end cannot see by itself that these may go from one of its threads to another.
    passes: IntoDynSyncSend<Sequence>,
    generator: Generator,
}

/// A function that has been compiled. It lies in the memory of the worker until the next one comes.
pub struct Compiled<'w> {
    symbol: &'w str,
    graph: GraphRef<'w>,
    code: ori_x64::Function<'w>,
}

impl<'tcx> Worker<'tcx> {
    /// Functions only have names that the linker can use if there is no mistake in the crate.
    pub fn new(sess: &Session, has_names: bool) -> Self {
        let passes = Sequence::new(&passes(sess)).expect("names that no pass has are refused before");
        Worker { graphs: Graphs::new(has_names), passes: IntoDynSyncSend(passes), generator: Generator::default() }
    }

    /// Compiles a function. What is wrong with it is reported, and then there is no code.
    pub fn compile(&mut self, tcx: TyCtxt<'tcx>, body: LocalDefId) -> Option<Compiled<'_>> {
        let lowered = self.graphs.function(tcx, body)?;
        let graph = self.passes.0.run(&lowered.graph);
        Some(Compiled { symbol: lowered.symbol, graph, code: self.generator.compile(&graph) })
    }

    /// Checks a body, and adds what is wanted of it if it is a function in which nothing is wrong.
    fn make(&mut self, tcx: TyCtxt<'tcx>, body: LocalDefId, wanted: Wanted, made: &mut Made) {
        if matches!(wanted, Wanted::Nothing) {
            self.graphs.function(tcx, body);
            return;
        }
        let Some(compiled) = self.compile(tcx, body) else { return };
        let exported = tcx.codegen_fn_attrs(body).contains_extern_indicator();
        made.functions.add(compiled.symbol, exported, compiled.bytes(), compiled.calls());
        if matches!(wanted, Wanted::CodeAndGraphs) {
            let path = &with_no_trimmed_paths!(tcx.def_path_str(body));
            let item = Item { kind: ItemKind::Function, path, symbol: compiled.symbol, exported };
            made.graphs.add(item, &compiled.graph);
        }
    }
}

impl<'w> Compiled<'w> {
    pub fn bytes(&self) -> &'w [u8] {
        self.code.bytes
    }

    /// Where in its code the addresses of which other functions belong.
    pub fn calls(&self) -> impl Iterator<Item = (u32, &'w str)> {
        let graph = self.graph;
        self.code.calls.iter().map(move |(at, called)| (*at, graph.text_of(*called)))
    }
}

/// Makes and checks the graphs of functions.
struct Graphs<'tcx> {
    lowering: Lowering<'tcx>,
    checker: Checker,
}

impl<'tcx> Graphs<'tcx> {
    fn new(has_names: bool) -> Self {
        Graphs { lowering: Lowering::new(has_names), checker: Checker::default() }
    }

    /// The graph of a function, if nothing is wrong with it. What is wrong is reported. Other bodies than those of
    /// functions, such as the values of constants, are only checked.
    fn function(&mut self, tcx: TyCtxt<'tcx>, body: LocalDefId) -> Option<Lowered<'_>> {
        // The type checker has already said what is wrong.
        if tcx.typeck(body).tainted_by_errors.is_some() {
            return None;
        }
        let lowered = match self.lowering.lower(tcx, body) {
            Ok(lowered) => lowered?,
            Err(missing) => {
                missing.into_iter().for_each(|found| report::unsupported(tcx, found));
                return None;
            }
        };
        check_safety(tcx, body);
        if let Err(broken) = self.checker.check(&lowered.graph)
            // Nothing fits a type that the front end could not make out. What happens to the variables is right all the
            // same.
            && tcx.dcx().has_errors().is_none()
        {
            bug!("the graph of {body:?} breaks a rule: {broken}\n{}", lowered.graph);
        }
        check_recursion(tcx, body, &lowered);
        // As with rustc, that is the first thing to mend.
        if check_constness(tcx, body, lowered.calls) {
            return None;
        }
        let variables = Variables::new(&lowered.graph);
        let mistakes = variables.mistakes();
        mistakes.iter().for_each(|mistake| report::finding(tcx, body, &lowered, mistake));
        report::needless(tcx, body, &lowered, &variables.needless());
        mistakes.is_empty().then_some(lowered)
    }
}

/// Warns if the function cannot get anywhere without calling itself.
fn check_recursion(tcx: TyCtxt<'_>, body: LocalDefId, lowered: &Lowered<'_>) {
    let leads_back = |call: &Call| call.function == body.to_def_id();
    if !lowered.calls.iter().any(leads_back) {
        return;
    }
    let (back, others): (Vec<&Call>, Vec<&Call>) = lowered.calls.iter().partition(|call| leads_back(call));
    let types = tcx.typeck(body);
    let last = others.into_iter().filter(|call| types.node_type(call.id).is_never());
    let [calls, last]: [Vec<u32>; 2] =
        [back.iter().map(|call| call.stretch).collect(), last.map(|call| call.stretch).collect()];
    let endless = ori_check::endless(&lowered.graph, &calls, &last);
    if !endless.is_empty() {
        let places: Vec<Span> = endless.into_iter().map(|call| tcx.hir_span(back[call].id)).collect();
        report::endless(tcx, body, &places);
    }
}
