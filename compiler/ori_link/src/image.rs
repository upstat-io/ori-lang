//! The file of a program while it is put together, one section after another.

use object::LittleEndian as LE;
use object::elf::{ProgramHeader64, SHF_ALLOC, SHT_STRTAB, SectionHeader64};
use object::pod::{Pod, bytes_of};
use object::{U32, U64};

/// The unit in which the system gives out memory and the rights to it.
pub const PAGE: u64 = 0x1000;

/// What a section holds, as the ELF format describes it.
#[derive(Clone, Copy)]
pub struct Kind {
    pub name: &'static str,
    pub kind: u32,
    pub flags: u64,
    pub align: u64,
    /// The size of each entry, for those that are tables.
    pub entry: u64,
}

/// Where a section lies, in the file and in memory.
#[derive(Clone, Copy, Default)]
pub struct Place {
    pub number: u32,
    pub offset: u64,
    pub address: u64,
    pub size: u64,
}

/// Names, each with a zero behind it. They are referred to by where they begin.
pub struct Strings(pub Vec<u8>);

impl Default for Strings {
    /// The first one is empty.
    fn default() -> Self {
        Strings(vec![0])
    }
}

impl Strings {
    /// Adds a name, given in parts.
    pub fn add(&mut self, parts: &[&str]) -> u32 {
        let begin = self.0.len() as u32;
        parts.iter().for_each(|part| self.0.extend_from_slice(part.as_bytes()));
        self.0.push(0);
        begin
    }
}

pub struct Image {
    pub bytes: Vec<u8>,
    /// How much further on everything lies in memory than in the file.
    shift: u64,
    sections: Vec<SectionHeader64<LE>>,
    names: Strings,
}

impl Image {
    /// An image that begins with so many zeros.
    pub fn new(zeros: usize) -> Self {
        let nothing = Kind { name: "", kind: 0, flags: 0, align: 0, entry: 0 };
        let sections = vec![header(0, nothing, Place::default())];
        Image { bytes: vec![0; zeros], shift: 0, sections, names: Strings::default() }
    }

    /// The address of what is written next.
    pub fn address(&self) -> u64 {
        self.bytes.len() as u64 + self.shift
    }

    /// Goes on with the next page in memory. In the file there is no gap.
    pub fn turn_page(&mut self) {
        self.shift += PAGE;
    }

    /// Fills up to a multiple of `align`.
    pub fn align(&mut self, align: u64, with: u8) {
        self.bytes.resize(self.bytes.len().next_multiple_of(align as usize), with);
    }

    /// Adds a section with these contents.
    pub fn add(&mut self, kind: Kind, contents: &[u8]) -> Place {
        self.align(kind.align, 0);
        let begin = self.bytes.len();
        self.bytes.extend_from_slice(contents);
        self.section(kind, begin)
    }

    /// Makes a section of everything that was written since the file had this size.
    pub fn section(&mut self, kind: Kind, begin: usize) -> Place {
        let is_loaded = kind.flags & u64::from(SHF_ALLOC) != 0;
        let address = if is_loaded { begin as u64 + self.shift } else { 0 };
        self.list(kind, begin as u64, address, (self.bytes.len() - begin) as u64)
    }

    /// Adds a section that takes the rest of the page in memory and nothing in the file.
    pub fn rest_of_page(&mut self, kind: Kind) -> Place {
        let address = self.address();
        self.list(kind, self.bytes.len() as u64, address, address.next_multiple_of(PAGE) - address)
    }

    fn list(&mut self, kind: Kind, offset: u64, address: u64, size: u64) -> Place {
        let place = Place { number: self.sections.len() as u32, offset, address, size };
        self.sections.push(header(self.names.add(&[kind.name]), kind, place));
        place
    }

    /// Says which other section one refers to, and the number that its kind demands besides.
    pub fn refer(&mut self, from: Place, to: Place, more: u32) {
        let header = &mut self.sections[from.number as usize];
        header.sh_link = U32::new(LE, to.number);
        header.sh_info = U32::new(LE, more);
    }

    /// Writes the list of all sections to the end. Gives where it begins, how long it is, and which of them holds the
    /// names of all.
    pub fn list_sections(&mut self) -> (u64, u16, u16) {
        // Its own name is among them.
        let name = self.names.add(&[".shstrtab"]);
        let kind = Kind { name: "", kind: SHT_STRTAB, flags: 0, align: 1, entry: 0 };
        let place = Place { offset: self.bytes.len() as u64, size: self.names.0.len() as u64, ..Place::default() };
        self.bytes.extend_from_slice(&self.names.0);
        self.sections.push(header(name, kind, place));
        self.align(8, 0);
        let begin = self.bytes.len() as u64;
        self.sections.iter().for_each(|header| self.bytes.extend_from_slice(bytes_of(header)));
        let count = self.sections.len() as u16;
        (begin, count, count - 1)
    }

    /// Writes over what is there already.
    pub fn replace<T: Pod>(&mut self, at: u64, value: &T) {
        let bytes = bytes_of(value);
        self.bytes[at as usize..][..bytes.len()].copy_from_slice(bytes);
    }
}

fn header(name: u32, kind: Kind, place: Place) -> SectionHeader64<LE> {
    SectionHeader64 {
        sh_name: U32::new(LE, name),
        sh_type: U32::new(LE, kind.kind),
        sh_flags: U64::new(LE, kind.flags),
        sh_addr: U64::new(LE, place.address),
        sh_offset: U64::new(LE, place.offset),
        sh_size: U64::new(LE, place.size),
        sh_link: U32::new(LE, 0),
        sh_info: U32::new(LE, 0),
        sh_addralign: U64::new(LE, kind.align),
        sh_entsize: U64::new(LE, kind.entry),
    }
}

/// How the system maps a part of the file, from one section to another one, into memory.
pub fn segment(kind: u32, flags: u32, align: u64, from: Place, to: Place) -> ProgramHeader64<LE> {
    let size = to.offset + to.size - from.offset;
    ProgramHeader64 {
        p_type: U32::new(LE, kind),
        p_flags: U32::new(LE, flags),
        p_offset: U64::new(LE, from.offset),
        p_vaddr: U64::new(LE, from.address),
        p_paddr: U64::new(LE, from.address),
        p_filesz: U64::new(LE, size),
        p_memsz: U64::new(LE, size),
        p_align: U64::new(LE, align),
    }
}
