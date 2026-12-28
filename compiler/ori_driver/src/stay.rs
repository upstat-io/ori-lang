//! A compiler that stays after a build, so that the next one does not begin from nothing.
//!
//! It builds again with every line on standard input, until there are no more. After each build it says in one line on
//! standard output what it has built: `built all`, `built only` with the path of a single function, or `built nothing` if
//! no file has changed. If there is something wrong with the crate, it says `failed` instead. Messages about the crate go
//! where they always go.
//!
//! What is known about a crate never changes. A function that has changed becomes a second definition beside the first
//! one, and takes its place in the program. That is possible if nothing has changed but what is between the braces of a
//! single function, if nothing has to be said about the new version, nor about what the old one has used, and if no other
//! function depends on where it stands. Whenever that is not certain, the whole crate is built again. So the result is
//! always what a compiler makes that has just been started.
//!
//! What is known about the versions of functions stays in memory until the whole crate is built again, which happens at the
//! latest when they are as much text as the crate itself.

use std::io::{self, BufRead};
use std::mem;
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use ori_link::{Functions, Program};
use ori_lower::symbol;
use rustc_data_structures::fx::FxHashMap;
use rustc_errors::FatalError;
use rustc_interface::passes;
use rustc_interface::replace::Names;
use rustc_middle::ty::print::with_no_trimmed_paths;
use rustc_middle::ty::{Instance, TyCtxt};
use rustc_session::Session;
use rustc_span::FileName;
use rustc_span::def_id::LocalDefId;

use crate::build::{self, Built};
use crate::compile::Worker;
use crate::job::Job;
use crate::sources::{Sources, Told};
use crate::{output, requests, show};

use self::change::{Change, Files, Piece};
use self::places::{Place, Places};
use self::uses::Uses;

mod change;
mod places;
mod uses;

/// What comes after the builds that one session can do.
enum Next {
    /// To say what has been built last, which has not been done yet.
    Say(String),
    /// To wait until somebody asks for another build.
    Ask,
    /// To build the whole crate, since somebody has asked already.
    Build,
    End,
}

/// Builds as often as somebody asks for it. The process ends as the last build did.
pub fn stay(job: &Job, mut sources: Sources) {
    loop {
        let (began, told) = (SystemTime::now(), sources.note());
        let next = rustc_errors::catch_fatal_errors(|| build::build(job, sources, |built| after(built, &told, began)));
        let goes_on = match next {
            // Something was asked that needs no build.
            Ok(None) | Ok(Some(Next::End)) => false,
            Ok(Some(Next::Build)) => true,
            Ok(Some(Next::Ask)) => is_asked(),
            Ok(Some(Next::Say(built))) => {
                say(&built);
                is_asked()
            }
            Err(_) => {
                show("failed\n");
                is_asked() || FatalError.raise()
            }
        };
        if !goes_on {
            return;
        }
        sources = Sources::default();
    }
}

/// What has been built if it was the whole crate.
const ALL: &str = "all";

/// Goes on with a crate that has been built, as long as its functions change one at a time. The build began at the time
/// that is given.
fn after(built: Built, told: &Mutex<Told>, began: SystemTime) -> Next {
    let sess = built.tcx.sess;
    if let Some(next) = conclude(sess, ALL) {
        return next;
    }
    let told = mem::take(&mut *told.lock().unwrap_or_else(PoisonError::into_inner));
    let krate = sess.time("prepare_changes", || Crate::of(built, told, began));
    let Some(mut krate) = krate else { return Next::Ask };
    while is_asked() {
        let Some(built) = krate.build() else { return Next::Build };
        if let Some(next) = conclude(sess, &built) {
            return next;
        }
    }
    Next::End
}

/// Says what has been built. If there was something to say about the crate, then its session has to end first.
fn conclude(sess: &Session, built: &str) -> Option<Next> {
    let is_silent = sess.dcx().is_silent();
    requests::remark(sess);
    if !is_silent {
        // Whether there were any mistakes, and how many warnings there were, is only settled at the end of the session.
        return Some(Next::Say(built.into()));
    }
    // The next build says all of this again, and counts it anew.
    sess.finish_diagnostics();
    sess.dcx().reset_err_count();
    say(built);
    None
}

fn say(built: &str) {
    show(&format!("built {built}\n"));
}

/// Waits until somebody asks for another build. Nobody will if standard input is at its end.
fn is_asked() -> bool {
    io::stdin().lock().read_until(b'\n', &mut vec![]).is_ok_and(|size| size > 0)
}

/// A crate that has been built and can take in new versions of its functions.
struct Crate<'ra, 'tcx> {
    tcx: TyCtxt<'tcx>,
    names: Names<'ra, 'tcx>,
    functions: Functions,
    /// The program, if the current version of every function is in it.
    program: Option<Program>,
    files: Files,
    places: Places,
    uses: Uses,
    /// The definition that stands for a function now, if it is not the first one.
    newest: FxHashMap<LocalDefId, LocalDefId>,
    worker: Worker<'tcx>,
    /// How many texts have been read that are no files.
    texts: usize,
    /// How many bytes of text these can still have.
    room: usize,
}

/// The least number of bytes that all versions together can have before the whole crate is built again. For each of them
/// this process holds about 60 in memory. A small crate is built in no time, but not so quickly that nobody would notice.
const LEAST_ROOM: usize = 1 << 20;

impl<'ra, 'tcx> Crate<'ra, 'tcx> {
    fn of(built: Built<'ra, 'tcx>, told: Told, began: SystemTime) -> Option<Self> {
        let Built { tcx, names, functions, program } = built;
        let mut names = names?;
        // The graph of a crate is only put together in a build of all of it, and only then is it known what to say about
        // the text of each file.
        let opts = &tcx.sess.opts;
        if !names.prepare() || opts.cg.save_temps || opts.unstable_opts.checksum_hash_algorithm.is_some() {
            return None;
        }
        let places = Places::of(tcx, &names, &told.texts);
        let uses = Uses::of(tcx, names.expects_unused());
        // Then building all of it again costs about as much as what has been built since the last time.
        let room = told.texts.iter().map(|(_, text)| text.len()).sum::<usize>().max(LEAST_ROOM);
        Some(Crate {
            tcx,
            names,
            functions,
            program,
            files: Files::new(tcx, told, began)?,
            places,
            uses,
            newest: FxHashMap::default(),
            worker: Worker::new(tcx.sess, true),
            texts: 0,
            room,
        })
    }

    /// Builds again if a new version of one function is all that it takes, and tells which one that was. All files are
    /// written in any case, since somebody may have removed them.
    fn build(&mut self) -> Option<String> {
        let tcx = self.tcx;
        let built = match tcx.sess.time("find_change", || self.files.change()) {
            Change::Nothing => "nothing".into(),
            Change::Piece(piece) => self.follow(piece)?,
            Change::Much => return None,
        };
        passes::write_dep_info(tcx);
        self.program = output::write(tcx, &self.functions, self.program.take(), true);
        build::check_names(tcx);
        Some(built)
    }

    /// Takes in a piece of text that has come in the place of another one, if both lie in the same function.
    fn follow(&mut self, piece: Piece) -> Option<String> {
        let (tcx, file) = (self.tcx, piece.file);
        let place = self.places.find(&piece, self.files.text(file))?;
        let old = self.files.text(file).get(place.old.clone())?.to_owned();
        self.places.follow(&piece);
        self.files.follow(piece);
        let new = self.files.text(file).get(place.new.clone())?.to_owned();
        tcx.dcx().in_silence(|| self.replace(&place, old, new))?;
        Some(format!("only {}", with_no_trimmed_paths!(tcx.def_path_str(place.function))))
    }

    /// Puts a new version in the place of a function. Gives nothing back if that would leave out something that has to be
    /// said about the crate.
    fn replace(&mut self, place: &Place, old_text: String, new_text: String) -> Option<()> {
        let tcx = self.tcx;
        let old = match self.newest.get(&place.function) {
            Some(newest) => *newest,
            None => {
                let name = self.name(&old_text)?;
                self.names.stands_alone(name, old_text).then_some(place.function)?
            }
        };
        let name = self.name(&new_text)?;
        let new = tcx.sess.time("take_in", || self.names.take_in(place.function, name, new_text))?;
        tcx.sess.time("check_version", || new.check(tcx));
        let compiled = tcx.sess.time("compile_version", || self.worker.compile(tcx, new.function))?;

        let imports = |function| &tcx.typeck(function).used_trait_imports;
        let keeps_uses = imports(old) == imports(new.function)
            && self.names.forget(old, new.function)
            && tcx.sess.time("follow_uses", || self.uses.replace(tcx, place.function, [old, new.function]));
        if !keeps_uses {
            return None;
        }
        tcx.sess.time("lint_version", || new.lint(tcx));

        // The first version goes on giving the name to all others.
        let number = self.functions.find(symbol(tcx, Instance::mono(tcx, place.function.to_def_id())))?;
        self.functions.replace(number, compiled.bytes(), compiled.calls());
        self.program.take_if(|program| !program.replace(&self.functions, number));
        self.newest.insert(place.function, new.function);
        Some(())
    }

    /// A name for a text that the front end is to read, since it takes two of the same name for one. There is none if there
    /// is no room for the text any more.
    fn name(&mut self, text: &str) -> Option<FileName> {
        self.room = self.room.checked_sub(text.len())?;
        self.texts += 1;
        Some(FileName::Custom(format!("version {}", self.texts)))
    }
}
