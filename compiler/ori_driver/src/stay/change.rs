//! What has changed in the files of a crate.

use std::fs::{self, File};
use std::io::Read;
use std::ops::Range;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rustc_middle::ty::TyCtxt;
use rustc_span::source_map::{FileLoader, RealFileLoader};

use crate::link;
use crate::sources::Told;

pub enum Change {
    Nothing,
    Piece(Piece),
    /// More than one piece of text, or something else than text.
    Much,
}

/// A piece of a file that something else has taken the place of.
pub struct Piece {
    /// Which of the texts it is.
    pub file: usize,
    /// Where the piece was.
    pub old: Range<usize>,
    /// What is there now.
    pub new: String,
    mark: Option<Mark>,
}

/// Every file that has a part in a crate, as it was when the crate was built last.
pub struct Files {
    texts: Vec<Text>,
    /// All others, among them those of other crates and the system's libraries.
    others: Vec<(PathBuf, Mark)>,
    /// Where the front end has looked for a file, and whether there was one.
    are_there: Vec<(PathBuf, bool)>,
    /// What has been read last. It is only kept to have the room for what is read next.
    bytes: Vec<u8>,
}

struct Text {
    path: PathBuf,
    text: String,
    /// What the system notes about the file as long as this is what it holds. Nothing if that is not certain.
    mark: Option<Mark>,
}

impl Files {
    /// `told` holds what the front end has asked about files since the build began, and what it was told. Gives nothing
    /// back if that cannot be compared with what there will be later.
    pub fn new(tcx: TyCtxt<'_>, told: Told, began: SystemTime) -> Option<Files> {
        let unchanged = |path: &Path| Mark::of(path).filter(|mark| mark.is_older_than(began));
        let text = |(path, text): (PathBuf, String)| Text { mark: unchanged(&path), path, text };
        // What was in the others is not known, so they must have been the same all the time.
        let other = |path: PathBuf| unchanged(&path).map(|mark| (path, mark));
        let crates = tcx.crates(()).iter().flat_map(|krate| tcx.used_crate_source(*krate).paths().cloned());
        let others = told.others.into_iter().chain(crates).chain(link::files(tcx).unwrap_or_default());
        Some(Files {
            texts: told.texts.into_iter().map(text).collect(),
            others: others.map(other).collect::<Option<_>>()?,
            are_there: told.are_there,
            bytes: vec![],
        })
    }

    /// The text of a source file.
    pub fn text(&self, file: usize) -> &str {
        &self.texts[file].text
    }

    /// Takes over a change, so that it is none for the next build.
    pub fn follow(&mut self, piece: Piece) {
        let text = &mut self.texts[piece.file];
        text.text.replace_range(piece.old, &piece.new);
        text.mark = piece.mark;
    }

    /// Compares what there was with what the front end would find now.
    pub fn change(&mut self) -> Change {
        let Files { texts, others, are_there, bytes } = self;
        if !are_there.iter().all(|(path, is_there)| RealFileLoader.file_exists(path) == *is_there)
            || !others.iter().all(|(path, mark)| Mark::of(path).as_ref() == Some(mark))
        {
            return Change::Much;
        }
        let mut change = Change::Nothing;
        for (file, Text { path, text, mark }) in texts.iter_mut().enumerate() {
            let begin = SystemTime::now();
            let Some(now) = Mark::of(path) else { return Change::Much };
            if mark.as_ref() == Some(&now) {
                continue;
            }
            let now = now.is_older_than(begin).then_some(now);
            if read(path, bytes).is_none() {
                return Change::Much;
            }
            let Some([old, new]) = difference(text.as_bytes(), bytes) else {
                *mark = now;
                continue;
            };
            // Two characters can have a part of their bytes in common.
            let whole = text.floor_char_boundary(old.start)..text.ceil_char_boundary(old.end);
            let new = str::from_utf8(&bytes[whole.start..new.end + (whole.end - old.end)]);
            let (Change::Nothing, Ok(new)) = (&change, new) else { return Change::Much };
            change = Change::Piece(Piece { file, old: whole, new: new.into(), mark: now });
        }
        change
    }
}

/// Reads all of a file. Gives nothing back if that is not possible, or if it is longer than places in it can say.
fn read(path: &Path, into: &mut Vec<u8>) -> Option<()> {
    into.clear();
    File::open(path).ok()?.read_to_end(into).ok()?;
    u32::try_from(into.len()).is_ok().then_some(())
}

/// What the system notes about a file. It changes whenever somebody writes to the file or puts another one in its place.
#[derive(PartialEq)]
struct Mark {
    file: [u64; 2],
    changed: [i64; 2],
}

impl Mark {
    /// The system does not look at the clock for each change, and takes the time of its last look.
    const BETWEEN_LOOKS: Duration = Duration::from_millis(20);

    /// Whether nobody has written to the file at this time or later. If somebody has, more may follow that leaves the
    /// same mark.
    fn is_older_than(&self, time: SystemTime) -> bool {
        let [seconds, more] = self.changed;
        let since_1970 = time.duration_since(UNIX_EPOCH).unwrap_or_default().saturating_sub(Self::BETWEEN_LOOKS);
        (seconds, more) < (since_1970.as_secs() as i64, since_1970.subsec_nanos().into())
    }

    /// Gives nothing back for something else than a file. A pipe gives everything only once, and that has to be to the
    /// front end.
    fn of(path: &Path) -> Option<Mark> {
        let known = fs::metadata(path).ok().filter(|known| known.is_file())?;
        Some(Mark { file: [known.dev(), known.ino()], changed: [known.ctime(), known.ctime_nsec()] })
    }
}

/// The place of what is different, in the one text and in the other. What is the same before it comes first.
fn difference(old: &[u8], new: &[u8]) -> Option<[Range<usize>; 2]> {
    /// Whole blocks are compared much faster than single bytes.
    const BLOCK: usize = 4096;
    if old == new {
        return None;
    }
    let blocks = old.as_chunks::<BLOCK>().0.iter().zip(new.as_chunks::<BLOCK>().0);
    let same = blocks.take_while(|(old, new)| old == new).count() * BLOCK;
    let begin = same + old[same..].iter().zip(&new[same..]).take_while(|(old, new)| old == new).count();

    let (old_rest, new_rest) = (&old[begin..], &new[begin..]);
    let blocks = old_rest.as_rchunks::<BLOCK>().1.iter().rev().zip(new_rest.as_rchunks::<BLOCK>().1.iter().rev());
    let same = blocks.take_while(|(old, new)| old == new).count() * BLOCK;
    let (old_rest, new_rest) = (&old_rest[..old_rest.len() - same], &new_rest[..new_rest.len() - same]);
    let same = same + old_rest.iter().rev().zip(new_rest.iter().rev()).take_while(|(old, new)| old == new).count();
    Some([begin..old.len() - same, begin..new.len() - same])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_older_only_if_it_changed_well_before() {
        let mark = |changed| Mark { file: [1, 2], changed };
        let time = UNIX_EPOCH + Duration::new(100, 30_000_000);
        for (changed, is_older) in
            [([99, 999_999_999], true), ([100, 9_999_999], true), ([100, 10_000_000], false), ([101, 0], false)]
        {
            assert_eq!(mark(changed).is_older_than(time), is_older, "{changed:?}");
        }
    }

    #[test]
    fn a_difference_is_as_small_as_it_can_be() {
        let find = |old: &str, new: &str| difference(old.as_bytes(), new.as_bytes());
        assert_eq!(find("a + b", "a + b"), None);
        assert_eq!(find("a + b", "a - b"), Some([2..3, 2..3]));
        assert_eq!(find("ab", "aab"), Some([1..1, 1..2]));
        assert_eq!(find("aaa", "aa"), Some([2..3, 2..2]));
        assert_eq!(find("", "x"), Some([0..0, 0..1]));
        assert_eq!(find("one", ""), Some([0..3, 0..0]));
    }

    #[test]
    fn it_is_found_in_long_texts_too() {
        let text = |piece: &str| format!("{}{piece}{}", "x".repeat(10_000), "y".repeat(9_000));
        let at = 10_000;
        assert_eq!(difference(text("1").as_bytes(), text("234").as_bytes()), Some([at..at + 1, at..at + 3]));
        assert_eq!(difference(text("").as_bytes(), text("x").as_bytes()), Some([at..at, at..at + 1]));
        assert_eq!(
            difference(text("y").as_bytes(), text("").as_bytes()),
            Some([at + 9_000..at + 9_001, at + 9_000..at + 9_000])
        );
    }
}
