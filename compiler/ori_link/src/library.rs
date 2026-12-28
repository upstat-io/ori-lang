//! What a linker needs to know about a shared library.

use std::str;

use object::LittleEndian;
use object::elf::{DT_SONAME, FileHeader64, SHT_DYNSYM, STT_FUNC, STT_GNU_IFUNC, gnu_hash};
use object::read::elf::{Dyn, FileHeader, GnuHashTable, SectionHeader, Sym, SymbolTable, VersionTable};

type Elf = FileHeader64<LittleEndian>;

const ENDIAN: LittleEndian = LittleEndian;

/// A shared library, read from the contents of its file.
pub struct Library<'f> {
    /// The name by which programs ask the system for it.
    pub(crate) name: &'f str,
    symbols: SymbolTable<'f, Elf>,
    by_hash: GnuHashTable<'f, Elf>,
    versions: VersionTable<'f, Elf>,
}

/// Something that a library offers.
pub(crate) struct Offered<'f> {
    pub is_function: bool,
    /// The version that new programs get, if the library tells versions apart.
    pub version: Option<&'f str>,
}

impl<'f> Library<'f> {
    /// None if this is no shared library for the same machine, or one that lacks the tables which all of them have today.
    pub fn read(file: &'f [u8]) -> Option<Library<'f>> {
        let header = Elf::parse(file).ok()?;
        if header.e_machine(ENDIAN) != object::elf::EM_X86_64 || header.e_type(ENDIAN) != object::elf::ET_DYN {
            return None;
        }
        let sections = header.sections(ENDIAN, file).ok()?;
        let symbols = sections.symbols(ENDIAN, file, SHT_DYNSYM).ok()?;
        let (by_hash, _) = sections.gnu_hash(ENDIAN, file).ok()??;
        let versions = sections.versions(ENDIAN, file).ok()?.unwrap_or_default();
        let (entries, strings) = sections.iter().find_map(|section| section.dynamic(ENDIAN, file).ok()?)?;
        let name = entries.iter().find(|entry| entry.d_tag(ENDIAN) == DT_SONAME)?;
        let strings = sections.strings(ENDIAN, file, strings).ok()?;
        let name = strings.get(name.val32(ENDIAN)?).ok()?;
        Some(Library { name: str::from_utf8(name).ok()?, symbols, by_hash, versions })
    }

    /// What the library offers under a name.
    pub(crate) fn find(&self, name: &str) -> Option<Offered<'f>> {
        let name = name.as_bytes();
        let (at, symbol) = self.by_hash.find(ENDIAN, name, gnu_hash(name), None, &self.symbols, &self.versions)?;
        let version = self.versions.version(self.versions.version_index(ENDIAN, at)).ok()?;
        let version = version.map(|version| str::from_utf8(version.name())).transpose().ok()?;
        // Of some functions there are several, and the loader asks the library which one suits the processor.
        let is_function = matches!(symbol.st_type(), STT_FUNC | STT_GNU_IFUNC);
        Some(Offered { is_function, version })
    }

    /// The names that the library itself expects somebody else to offer.
    pub(crate) fn asks_for(&self) -> impl Iterator<Item = &'f str> {
        // What it offers comes behind these.
        let symbols = self.symbols.symbols().iter().take(self.by_hash.symbol_base() as usize);
        let strings = self.symbols.strings();
        symbols.filter_map(move |symbol| str::from_utf8(symbol.name(ENDIAN, strings).ok()?).ok())
    }
}
