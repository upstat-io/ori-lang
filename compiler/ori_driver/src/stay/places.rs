//! Where the functions of a crate stand in its files.

use std::ops::Range;
use std::path::{Path, PathBuf};

use rustc_data_structures::fx::FxHashMap;
use rustc_hir::ItemKind;
use rustc_hir::def::DefKind;
use rustc_interface::replace::Names;
use rustc_middle::ty::TyCtxt;
use rustc_span::def_id::{LOCAL_CRATE, LocalDefId};
use rustc_span::{BytePos, ExpnId, ExpnKind, FileName, MacroKind, Span};

use super::change::Piece;

/// A function that has changed between its braces and nowhere else.
pub struct Place {
    pub function: LocalDefId,
    /// Where all of it was in the old text of its file.
    pub old: Range<usize>,
    /// Where it is now.
    pub new: Range<usize>,
}

/// Where a function stands in its file, and which one it is.
type Found = ([u32; 3], LocalDefId);

/// The functions of a crate that can be replaced one at a time, file by file.
pub struct Places {
    files: Vec<InFile>,
}

/// The functions in one file, in the order in which they stand there.
#[derive(Default)]
struct InFile {
    /// Where each of them begins, and where what is between its braces begins and ends. The brace that closes it is its
    /// last character.
    places: Vec<[u32; 3]>,
    functions: Vec<LocalDefId>,
    /// The places whose line or column the program tells.
    told: Vec<u32>,
}

impl Places {
    /// Finds the functions in the files that the front end has read.
    pub fn of<'tcx>(tcx: TyCtxt<'tcx>, names: &Names<'_, 'tcx>, texts: &[(PathBuf, String)]) -> Places {
        let by_path: FxHashMap<&Path, usize> =
            texts.iter().enumerate().map(|(at, (path, _))| (path.as_path(), at)).collect();
        // For each file that the crate consists of, where the front end begins to count in it, and which text it is.
        let mut begins: Vec<(u32, usize)> = vec![];
        for file in tcx.sess.source_map().files().iter().filter(|file| file.cnum == LOCAL_CRATE) {
            let FileName::Real(name) = &file.name else { continue };
            let Some(text) = name.local_path().and_then(|path| by_path.get(path)) else { continue };
            // In some texts the front end leaves out characters, and counts differently then.
            if file.src.as_ref().is_some_and(|src| **src == texts[*text].1) {
                begins.push((file.start_pos.0, *text));
            }
        }
        begins.sort_unstable();
        // A place may also lie in another file, which is not among these.
        let file_of = |place: BytePos| {
            let file = begins.partition_point(|(begin, _)| *begin <= place.0).checked_sub(1)?;
            Some(begins[file])
        };

        let mut found: Vec<Vec<Found>> = vec![vec![]; texts.len()];
        for function in tcx.hir_body_owners() {
            let Some([all, body]) = replaceable(tcx, names, function) else { continue };
            let Some((begin, text)) = file_of(all.lo()) else { continue };
            let place = [all.lo().0 - begin, body.lo().0 + 1 - begin, body.hi().0 - 1 - begin];
            let is_there = texts[text].1.get(place[1] as usize - 1..=place[2] as usize);
            if is_there.is_some_and(|body| body.starts_with('{') && body.ends_with('}')) {
                found[text].push((place, function));
            }
        }
        let mut files: Vec<InFile> = found.into_iter().map(InFile::of).collect();
        for place in names.told_places().map(Span::lo) {
            if let Some((begin, text)) = file_of(place)
                && (place.0 - begin) as usize <= texts[text].1.len()
            {
                files[text].told.push(place.0 - begin);
            }
        }
        files.iter_mut().for_each(|file| file.told.sort_unstable());
        Places { files }
    }

    /// The function that lies around a piece of text, if the piece is between its braces and the program goes on telling
    /// the same places without it. `text` is all of the file as it was.
    pub fn find(&self, piece: &Piece, text: &str) -> Option<Place> {
        let file = &self.files[piece.file];
        if file.tells_other_places(piece, text) {
            return None;
        }
        let at = file.behind(piece).checked_sub(1)?;
        let [begin, inner, end] = file.places[at].map(|at| at as usize);
        if piece.old.start < inner || end < piece.old.end {
            return None;
        }
        let new_end = end - piece.old.len() + piece.new.len();
        Some(Place { function: file.functions[at], old: begin..end + 1, new: begin..new_end + 1 })
    }

    /// Moves everything that comes behind a piece of text, since something else has taken its place.
    pub fn follow(&mut self, piece: &Piece) {
        let file = &mut self.files[piece.file];
        let (first, first_told) = (file.behind(piece), file.told_behind(piece));
        let (before, behind) = file.places.split_at_mut(first);
        // The function around the piece begins where it was.
        let end = before.last_mut().map(|[.., end]| end);
        let moved = end.into_iter().chain(behind.iter_mut().flatten()).chain(&mut file.told[first_told..]);
        moved.for_each(|at| *at = (*at as usize - piece.old.len() + piece.new.len()) as u32);
    }
}

impl InFile {
    /// Which function is the first one that begins behind a piece of text.
    fn behind(&self, piece: &Piece) -> usize {
        self.places.partition_point(|[begin, ..]| *begin as usize <= piece.old.start)
    }

    /// Which of the places that the program tells is the first one behind a piece of text.
    fn told_behind(&self, piece: &Piece) -> usize {
        self.told.partition_point(|at| (*at as usize) < piece.old.end)
    }

    /// Whether the program tells a place whose line or column is another one once something else has taken the place of a
    /// piece of `text`.
    fn tells_other_places(&self, piece: &Piece, text: &str) -> bool {
        let Some(next) = self.told.get(self.told_behind(piece)) else { return false };
        let [(lines, column), (new_lines, new_column)] = [&text[piece.old.clone()], &piece.new].map(end);
        let is_in_same_line = !text[piece.old.end..*next as usize].contains('\n');
        lines != new_lines || is_in_same_line && column != new_column
    }

    fn of(mut found: Vec<Found>) -> InFile {
        found.sort_unstable_by_key(|(place, _)| *place);
        // A file that is there as two modules has two functions in the same place.
        let ends_before = |one: usize, other: usize| match (found.get(one), found.get(other)) {
            (Some(([.., end], _)), Some(([begin, ..], _))) => end < begin,
            _ => true,
        };
        let is_alone =
            |at: &usize| at.checked_sub(1).is_none_or(|before| ends_before(before, *at)) && ends_before(*at, at + 1);
        let alone = (0..found.len()).filter(is_alone).map(|at| found[at]);
        let (places, functions) = alone.unzip();
        InFile { places, functions, told: vec![] }
    }
}

/// How many lines a text ends, and how many characters come after them.
fn end(text: &str) -> (usize, usize) {
    let last = text.rsplit('\n').next().unwrap_or(text);
    (text.matches('\n').count(), last.chars().count())
}

/// The places of a function with its attributes and of its body, if there can be another version of it: nothing lies
/// around it but modules, nothing inside of it is a definition, and no macro has written it.
fn replaceable(tcx: TyCtxt<'_>, names: &Names<'_, '_>, function: LocalDefId) -> Option<[Span; 2]> {
    if tcx.def_kind(function) != DefKind::Fn
        || tcx.def_kind(tcx.local_parent(function)) != DefKind::Mod
        || !is_written_by_hand(tcx, function)
        || !names.can_change(function)
    {
        return None;
    }
    let item = tcx.hir_expect_item(function);
    let ItemKind::Fn { generics, body, .. } = &item.kind else { return None };
    let body = tcx.hir_body(*body).value.span;
    let is_plain = generics.params.is_empty()
        && !item.span.from_expansion()
        && !body.from_expansion()
        && item.span.hi() == body.hi();
    let all = names.first_attribute(function).map_or(item.span, |first| item.span.with_lo(first));
    is_plain.then_some([all, body])
}

/// Whether no macro has written an item. The front end also counts it as an expansion if an attribute stands there that is
/// meant for another tool, and then there is no macro behind it.
fn is_written_by_hand(tcx: TyCtxt<'_>, item: LocalDefId) -> bool {
    let mut expansion = tcx.expn_that_defined(item);
    while expansion != ExpnId::root() {
        let data = expansion.expn_data();
        if data.macro_def_id.is_some() || !matches!(data.kind, ExpnKind::Macro(MacroKind::Attr, _)) {
            return false;
        }
        expansion = data.parent;
    }
    true
}
