//! A whole crate as columns, in memory and on disk.
//!
//! A file is a header, a list of where each column lies, and the columns exactly as they are in memory:
//!
//! | Part | What it holds |
//! |---|---|
//! | mark | the 8 bytes `ORIGRAPH` |
//! | format | the version of this layout, 32 bits |
//! | columns | how many columns follow, 32 bits |
//! | schema | a digest of the columns' names and element sizes, 64 bits |
//! | list | for each column, first byte and length in bytes, 64 bits each |
//! | columns | each begins at a multiple of 64 bytes |
//!
//! Numbers are little-endian. A file with another mark, format or schema is refused, so an old file is never misread.

use std::fmt;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::Path;

use crate::columns::{column_enum, columns};
use crate::graph::{Graph, GraphRef};

const MARK: &[u8; 8] = b"ORIGRAPH";
/// Goes up with every change to what the columns mean.
pub const FORMAT: u32 = 4;
const ALIGN: usize = 64;

column_enum! {
/// What sort of thing an item is.
ItemKind {
    Function,
}
}

columns! {
    /// The functions of a crate, as rows.
    Items,
    ItemsRef,
    ItemTable {
        Items {
            item_kind: ItemKind,
            /// 1 if other object files can see it.
            item_exported: u8,
        }
        /// Path and symbol of each item, one after the other.
        Names {
            item_names: u32 => Start(Letters),
        }
        Letters {
            item_text: u8,
        }
        /// Where each item's rows begin: for each item one number for each column of [`Graph`], and one more set at the
        /// end.
        Beginnings {
            item_starts: u32,
        }
    }
}

/// A function as it goes into a module.
pub struct Item<'a> {
    pub kind: ItemKind,
    /// Its path in the source, for people.
    pub path: &'a str,
    /// Its name for the linker.
    pub symbol: &'a str,
    pub exported: bool,
}

/// The functions of a crate. Their columns lie one after another, so a pass over the whole crate reads one array.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    items: Items,
    graphs: Graph,
}

impl Default for Module {
    fn default() -> Self {
        let mut items = Items::default();
        items.item_names.push(0);
        items.item_starts = vec![0; GraphRef::COLUMNS.len()];
        Module { items, graphs: Graph::default() }
    }
}

impl Module {
    pub fn add(&mut self, item: Item, graph: &GraphRef) {
        self.items.item_kind.push(item.kind);
        self.items.item_exported.push(item.exported.into());
        for name in [item.path, item.symbol] {
            self.items.item_text.extend_from_slice(name.as_bytes());
            self.items.item_names.push(self.items.item_text.len() as u32);
        }
        self.graphs.append(graph);
        self.items.item_starts.extend(self.graphs.view().lengths());
    }

    /// Adds the functions of another module behind these.
    pub fn append(&mut self, other: &ModuleRef) {
        (0..other.len()).for_each(|at| self.add(other.item(at), &other.graph(at)));
    }

    pub fn view(&self) -> ModuleRef<'_> {
        ModuleRef { items: self.items.view(), graphs: self.graphs.view() }
    }

    pub fn write(&self, out: &mut impl Write) -> io::Result<()> {
        let parts = [&self.items.view().bytes()[..], &self.graphs.view().bytes()].concat();
        let mut at = (24 + 16 * parts.len()).next_multiple_of(ALIGN);
        let mut head = vec![];
        head.extend_from_slice(MARK);
        head.extend_from_slice(&FORMAT.to_le_bytes());
        head.extend_from_slice(&(parts.len() as u32).to_le_bytes());
        head.extend_from_slice(&schema().to_le_bytes());
        for part in &parts {
            head.extend_from_slice(&(at as u64).to_le_bytes());
            head.extend_from_slice(&(part.len() as u64).to_le_bytes());
            at = (at + part.len()).next_multiple_of(ALIGN);
        }
        let mut written = 0usize;
        for part in std::iter::once(&head[..]).chain(parts) {
            out.write_all(&[0; ALIGN][..written.next_multiple_of(ALIGN) - written])?;
            written = written.next_multiple_of(ALIGN) + part.len();
            out.write_all(part)?;
        }
        Ok(())
    }

    /// Writes a graph file. It is put in place whole, so whoever has the one before it open goes on reading that.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let unfinished = path.with_added_extension(std::process::id().to_string());
        let written = fs::File::create(&unfinished).and_then(|file| {
            let mut file = BufWriter::new(file);
            self.write(&mut file)?;
            file.flush()
        });
        let placed = written.and_then(|()| fs::rename(&unfinished, path));
        if placed.is_err() {
            #[expect(clippy::let_underscore_must_use, reason = "there is only something to remove if it was begun")]
            let _ = fs::remove_file(&unfinished);
        }
        placed
    }
}

/// A module that lies somewhere else: in a [`Module`] or in a [`File`].
#[derive(Clone, Copy)]
pub struct ModuleRef<'m> {
    items: ItemsRef<'m>,
    graphs: GraphRef<'m>,
}

impl<'m> ModuleRef<'m> {
    pub fn len(&self) -> usize {
        self.items.item_kind.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn item(&self, at: usize) -> Item<'m> {
        let name = |n: usize| {
            let bytes = &self.items.item_text[self.items.item_names[n] as usize..self.items.item_names[n + 1] as usize];
            std::str::from_utf8(bytes).expect("checked when the file was opened, and written from strings")
        };
        Item {
            kind: self.items.item_kind[at],
            path: name(2 * at),
            symbol: name(2 * at + 1),
            exported: self.items.item_exported[at] != 0,
        }
    }

    pub fn graph(&self, at: usize) -> GraphRef<'m> {
        let columns = GraphRef::COLUMNS.len();
        let starts = self.items.item_starts;
        self.graphs.slice(&starts[at * columns..][..columns], &starts[(at + 1) * columns..][..columns])
    }

    /// Whether the rows of every item lie inside the columns.
    fn is_sound(&self) -> bool {
        let columns = GraphRef::COLUMNS.len();
        let Ok([items, names, _, beginnings]) = self.items.rows() else { return false };
        let starts = self.items.item_starts;
        names == 2 * items
            && self
                .items
                .item_names
                .windows(2)
                .all(|n| std::str::from_utf8(&self.items.item_text[n[0] as usize..n[1] as usize]).is_ok())
            && beginnings == (items + 1) * columns
            && starts.iter().zip(&starts[columns..]).all(|(a, b)| a <= b)
            && starts[items * columns..] == self.graphs.lengths()
    }
}

/// A digest of the names and sizes of all columns and of what they hold.
fn schema() -> u64 {
    let mut hash = blake3::Hasher::new();
    for column in &ItemsRef::COLUMNS {
        hash.update(format!("{column:?};").as_bytes());
    }
    for column in &GraphRef::COLUMNS {
        hash.update(format!("{column:?};").as_bytes());
    }
    u64::from_le_bytes(hash.finalize().as_bytes()[..8].try_into().expect("eight bytes"))
}

/// Why a file cannot be used.
#[derive(Debug)]
pub enum OpenError {
    Io(io::Error),
    /// It is not a graph file.
    Other,
    /// It was written by another version of this compiler.
    Version {
        format: u32,
    },
    /// It says so itself, but its contents do not add up.
    Damaged,
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpenError::Io(e) => write!(f, "it cannot be read: {e}"),
            OpenError::Other => f.write_str("it is not a graph file"),
            OpenError::Version { format } => {
                write!(f, "another version of ori wrote it (its format is {format}, this one reads {FORMAT})")
            }
            OpenError::Damaged => f.write_str("it is damaged"),
        }
    }
}

impl std::error::Error for OpenError {}

/// An open graph file. Its columns are used where they lie.
pub struct File {
    bytes: memmap2::Mmap,
}

impl File {
    pub fn open(path: &Path) -> Result<File, OpenError> {
        let file = fs::File::open(path).map_err(OpenError::Io)?;
        // SAFETY: `Module::save` puts files of this kind in place whole, and nobody changes them after that.
        #[expect(unsafe_code, reason = "a graph is used where it lies in its file")]
        let bytes = unsafe { memmap2::Mmap::map(&file) }.map_err(OpenError::Io)?;
        let file = File { bytes };
        file.read()?;
        Ok(file)
    }

    pub fn view(&self) -> ModuleRef<'_> {
        self.read().expect("checked when the file was opened")
    }

    fn read(&self) -> Result<ModuleRef<'_>, OpenError> {
        let all = &self.bytes[..];
        let u32_at = |at: usize| Some(u32::from_le_bytes(all.get(at..at + 4)?.try_into().expect("four bytes")));
        let u64_at = |at: usize| Some(u64::from_le_bytes(all.get(at..at + 8)?.try_into().expect("eight bytes")));
        if all.get(..8) != Some(MARK) {
            return Err(OpenError::Other);
        }
        let format = u32_at(8).ok_or(OpenError::Damaged)?;
        if format != FORMAT || u64_at(16) != Some(schema()) {
            return Err(OpenError::Version { format });
        }
        let count = ItemsRef::COLUMNS.len() + GraphRef::COLUMNS.len();
        let parts: Option<Vec<&[u8]>> = (0..count)
            .map(|n| {
                let (at, len) = (u64_at(24 + 16 * n)? as usize, u64_at(32 + 16 * n)? as usize);
                all.get(at..at.checked_add(len)?)
            })
            .collect();
        let module = parts.filter(|_| u32_at(12) == Some(count as u32)).and_then(|parts| {
            let (items, graphs) = parts.split_at(ItemsRef::COLUMNS.len());
            Some(ModuleRef { items: ItemsRef::from_bytes(items)?, graphs: GraphRef::from_bytes(graphs)? })
        });
        module.filter(|m| m.is_sound()).ok_or(OpenError::Damaged)
    }
}
