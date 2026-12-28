//! A program that the system can start, made without another linker.
//!
//! That is possible if everything that the crate calls is either in the crate itself or offered by a shared library. The
//! result is what other linkers make by default: the system may load it to any address, the loader looks up everything
//! before the program starts, and no memory can be both written and run.
//!
//! The file has three segments with rights of their own: what is only read, what is run, and what the loader fills in. In
//! the file they follow each other without a gap. In memory each of them begins a page further on, so that no page belongs
//! to two of them.

use std::mem::offset_of;
use std::ops::Range;

use object::LittleEndian as LE;
use object::elf::*;
use object::pod::bytes_of_slice;
use object::{I64, U16, U32, U64};

use crate::functions::{Call, Functions};
use crate::image::{Image, Kind, PAGE, Place, Strings, segment};
use crate::imports::Imports;
use crate::library::Library;

/// Why a program needs another linker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Obstacle {
    /// No such function is in the crate or in one of the libraries.
    Missing(String),
    /// The crate has it, and so does a library or what other linkers add to every program, or a library asks for it.
    /// Who gets whose is a matter of its own.
    Shared(String),
}

/// The program that loads all others and their libraries. Every program names it.
const LOADER: &[u8] = b"/lib64/ld-linux-x86-64.so.2\0";

/// The function of the C library that prepares everything, runs the program and ends the process.
const RUNS_ALL: &str = "__libc_start_main";

/// The first code that runs. It hands what the system has put on the stack to the function that runs all.
const BEGIN: [u8; 33] = [
    0x31, 0xed, // xor ebp, ebp ; nobody has called this
    0x49, 0x89, 0xd1, // mov r9, rdx ; what the loader wants to have run at the end
    0x5e, // pop rsi ; how many arguments the program is given
    0x48, 0x89, 0xe2, // mov rdx, rsp ; where they are
    0x48, 0x83, 0xe4, 0xf0, // and rsp, -16
    0x50, // push rax ; only for the alignment
    0x54, // push rsp ; where the stack ends
    0x45, 0x31, 0xc0, // xor r8d, r8d ; nothing else is to be run at the end
    0x31, 0xc9, // xor ecx, ecx ; nor at the beginning
    0x48, 0x8d, 0x3d, 0, 0, 0, 0, // lea rdi, [the program's own first function]
    0xe8, 0, 0, 0, 0,    // call the function that runs all
    0xf4, // hlt ; which never comes back
];
/// Where the distances to these two functions belong in it.
const TO_FIRST: u64 = 23;
const TO_RUNS_ALL: u64 = 28;

/// Goes on in a library, at the address that the loader has written into a table.
const JUMP: [u8; 8] = [0xff, 0x25, 0, 0, 0, 0, 0x66, 0x90]; // jmp [entry] ; nop
/// Where the distance to the entry belongs in it.
const TO_ENTRY: u64 = 2;

/// Functions begin at a multiple of this, since the processor reads code in pieces of this size.
const CODE: u64 = 16;
/// Stops a program that comes to a place between functions.
const BETWEEN: u8 = 0xcc;
/// The first byte of a jump. The distance follows it.
const GO_ON: u8 = 0xe9;

/// What other linkers define in every program, by themselves or through the files that they add to it, and whose name is
/// not reserved.
const START_FILES: [&str; 7] = ["_start", "_init", "_fini", "_edata", "_end", "_etext", "_dl_relocate_static_pie"];

/// Whether a name is kept for those who make compilers, linkers and libraries for C. What other linkers add to every
/// program may define it, or call it if somebody else does. Names that compilers make up for Rust (`_R`) and C++ (`_Z`)
/// begin in the same way, and nothing of that kind has one.
fn is_reserved(name: &str) -> bool {
    match name.as_bytes() {
        [b'_', b'R' | b'Z', ..] => false,
        [b'_', b'_' | b'A'..=b'Z', ..] => true,
        _ => false,
    }
}

const fn kind(name: &'static str, kind: u32, flags: u32, align: u64, entry: u64) -> Kind {
    Kind { name, kind, flags: flags as u64, align, entry }
}

const INTERP: Kind = kind(".interp", SHT_PROGBITS, SHF_ALLOC, 1, 0);
const IDENTITY: Kind = kind(".note.gnu.build-id", SHT_NOTE, SHF_ALLOC, 4, 0);
const EXPORTS: Kind = kind(".gnu.hash", SHT_GNU_HASH, SHF_ALLOC, 8, 0);
const IMPORTS: Kind = kind(".dynsym", SHT_DYNSYM, SHF_ALLOC, 8, 24);
const VERSIONS: Kind = kind(".gnu.version", SHT_GNU_VERSYM, SHF_ALLOC, 2, 2);
const NEEDED_VERSIONS: Kind = kind(".gnu.version_r", SHT_GNU_VERNEED, SHF_ALLOC, 8, 0);
const IMPORT_STRINGS: Kind = kind(".dynstr", SHT_STRTAB, SHF_ALLOC, 1, 0);
const RELOCATIONS: Kind = kind(".rela.dyn", SHT_RELA, SHF_ALLOC, 8, 24);
// Debuggers know by this name that each entry stands for a function of a library.
const JUMPS: Kind = kind(".plt.got", SHT_PROGBITS, SHF_ALLOC | SHF_EXECINSTR, 16, 8);
const TEXT: Kind = kind(".text", SHT_PROGBITS, SHF_ALLOC | SHF_EXECINSTR, CODE, 0);
const DYNAMIC: Kind = kind(".dynamic", SHT_DYNAMIC, SHF_ALLOC | SHF_WRITE, 8, 16);
const TABLE: Kind = kind(".got", SHT_PROGBITS, SHF_ALLOC | SHF_WRITE, 8, 8);
// Tools that take something out of the file keep only what lies in a section, and so nothing beyond this one.
const REST: Kind = kind(".relro_padding", SHT_NOBITS, SHF_ALLOC | SHF_WRITE, 1, 0);
const SYMBOLS: Kind = kind(".symtab", SHT_SYMTAB, 0, 8, 24);
const STRINGS: Kind = kind(".strtab", SHT_STRTAB, 0, 1, 0);

/// How many segments there are.
const SEGMENTS: usize = 9;
const SEGMENT_LIST: Place = {
    let offset = size_of::<FileHeader64<LE>>() as u64;
    Place { number: 0, offset, address: offset, size: (SEGMENTS * size_of::<ProgramHeader64<LE>>()) as u64 }
};

/// What somebody may want of a program besides that it runs.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wishes {
    /// That the names of its functions stay in it, for debuggers and the like.
    pub names: bool,
    /// That single functions can be replaced later. This leaves some room for code that is longer then.
    pub changes: bool,
}

/// Makes a program that begins with the function `start` of the crate.
pub fn program<'c>(
    functions: &'c Functions,
    start: &str,
    libraries: &[Library<'c>],
    wishes: Wishes,
) -> Result<Program, Obstacle> {
    let start = functions.find(start).ok_or_else(|| Obstacle::Missing(start.to_string()))?;
    check_exports(functions, libraries)?;
    let is_run = functions.reached([start]);
    let runs: Vec<usize> = (0..is_run.len()).filter(|function| is_run[*function]).collect();
    let mut jumps: Vec<Option<usize>> = vec![None; functions.names().len()];
    let mut called = vec![RUNS_ALL];
    for call in runs.iter().flat_map(|function| functions.calls_of(*function)) {
        let jump = &mut jumps[call.to as usize];
        if jump.is_none() && functions.with_name(call.to).is_none() {
            *jump = Some(called.len());
            called.push(functions.names().get(call.to));
        }
    }
    let imports = Imports::new(&called, libraries)?;
    Ok(Plan { functions, start, runs, jumps, imports }.write(wishes))
}

/// Makes sure that nobody but the crate itself could mean one of its functions.
fn check_exports(functions: &Functions, libraries: &[Library]) -> Result<(), Obstacle> {
    let is_exported = |name: &str| functions.find(name).is_some_and(|function| functions.all()[function].exported);
    let asked = START_FILES.into_iter().chain(libraries.iter().flat_map(Library::asks_for));
    let exported = functions.all().iter().filter(|function| function.exported);
    let offered = exported.map(|function| functions.names().get(function.name));
    let is_offered = |name: &str| libraries.iter().any(|library| library.find(name).is_some());
    let shared = asked
        .filter(|name| is_exported(name))
        .chain(offered.filter(|name| is_reserved(name) || is_offered(name)))
        .next();
    shared.map_or(Ok(()), |name| Err(Obstacle::Shared(name.to_string())))
}

/// A program that is finished, and what it takes to put other code into it.
pub struct Program {
    bytes: Vec<u8>,
    /// By function: where its code lies, if it is in the program.
    codes: Vec<Option<Spot>>,
    /// By name: the address of the jump that leads to an import of this name.
    jumps: Vec<Option<u64>>,
    /// The addresses behind all code where nothing lies yet.
    free: Range<u64>,
    /// How much further on code lies in memory than in the file.
    shift: u64,
    names: Option<Names>,
    /// Where in the file the mark begins that tells this program apart from all others.
    identity: usize,
}

/// Where the code of a function lies in memory.
#[derive(Clone, Copy)]
struct Spot {
    /// What others call. Once the code has moved, there is nothing but a jump to it here.
    entry: u64,
    code: u64,
    /// How many bytes nothing else needs from there on.
    room: u64,
}

/// The table with the names of the functions.
struct Names {
    /// Where it begins in the file.
    begin: u64,
    /// By function: the number of its entry.
    by_function: Vec<u32>,
}

/// How much free room there is behind the code, as a part of it, and in bytes at least.
const ROOM_PART: usize = 8;
const LEAST_ROOM: usize = 0x10000;

impl Program {
    /// What the file holds.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Puts in the code that a function has now. If that is not possible, the program is left as it was, and has to be
    /// made anew: the function may call something that is not in here yet, or there may be no room left.
    pub fn replace(&mut self, functions: &Functions, function: usize) -> bool {
        // Nobody calls a function that is not in here, and so it stays outside.
        let Some(mut spot) = self.codes[function] else { return true };
        let calls = functions.calls_of(function);
        let goal = |call: &Call| match functions.with_name(call.to) {
            Some(function) => self.codes[function].map(|spot| spot.entry),
            None => self.jumps.get(call.to as usize).copied().flatten(),
        };
        let Some(goals) = calls.iter().map(goal).collect::<Option<Vec<u64>>>() else { return false };

        let code = functions.code_of(function);
        let size = code.len() as u64;
        if spot.room < size {
            let room = size.next_multiple_of(CODE);
            if self.free.end - self.free.start < room {
                return false;
            }
            self.code_at(spot.code, spot.room).fill(BETWEEN);
            spot = Spot { code: self.free.start, room, ..spot };
            self.free.start += room;
            self.code_at(spot.entry, 1)[0] = GO_ON;
            connect(&mut self.bytes, self.shift, spot.entry + 1, spot.code);
            self.codes[function] = Some(spot);
        }
        let (own, rest) = self.code_at(spot.code, spot.room).split_at_mut(code.len());
        own.copy_from_slice(code);
        rest.fill(BETWEEN);
        for (call, goal) in calls.iter().zip(goals) {
            connect(&mut self.bytes, self.shift, spot.code + u64::from(call.at), goal);
        }
        if let Some(names) = &self.names {
            let entry = names.begin + u64::from(names.by_function[function]) * SYMBOLS.entry;
            let entry = &mut self.bytes[entry as usize..][..SYMBOLS.entry as usize];
            entry[offset_of!(Sym64<LE>, st_value)..][..8].copy_from_slice(&spot.code.to_le_bytes());
            entry[offset_of!(Sym64<LE>, st_size)..][..8].copy_from_slice(&size.to_le_bytes());
        }
        self.mark(spot);
        true
    }

    fn code_at(&mut self, address: u64, size: u64) -> &mut [u8] {
        &mut self.bytes[(address - self.shift) as usize..][..size as usize]
    }

    /// Tells the program apart from what it was before, and from any other that has begun as the same one.
    fn mark(&mut self, changed: Spot) {
        let mut hasher = blake3::Hasher::new();
        hasher.update(&self.bytes[self.identity..][..IDENTITY_SIZE]);
        hasher.update(&changed.code.to_le_bytes());
        hasher.update(self.code_at(changed.code, changed.room));
        let identity = hasher.finalize();
        self.bytes[self.identity..][..IDENTITY_SIZE].copy_from_slice(&identity.as_bytes()[..IDENTITY_SIZE]);
    }
}

/// What goes into a program.
struct Plan<'c> {
    functions: &'c Functions,
    start: usize,
    /// The functions that it can run, in their order.
    runs: Vec<usize>,
    /// By name: which of the imports it is, if it is one that the program calls.
    jumps: Vec<Option<usize>>,
    /// The first of them is the one that runs all.
    imports: Imports<'c>,
}

/// Where the sections lie that the loader reads.
struct ReadOnly {
    loader: Place,
    identity: Place,
    exports: Place,
    imports: Place,
    versions: Place,
    needed_versions: Option<Place>,
    strings: Place,
    relocations: Place,
}

/// Where the code lies.
struct Code {
    jumps: Place,
    text: Place,
    /// By function: its address, if it is in the program.
    addresses: Vec<u64>,
    /// The addresses at the end where nothing lies.
    free: Range<u64>,
}

impl Plan<'_> {
    fn write(&self, wishes: Wishes) -> Program {
        let mut image = Image::new((SEGMENT_LIST.offset + SEGMENT_LIST.size) as usize);
        let read_only = self.write_read_only(&mut image);
        image.turn_page();
        let code = self.write_code(&mut image, wishes.changes);
        image.turn_page();
        let dynamic = self.write_dynamic(&mut image, &read_only);
        let table = image.add(TABLE, &vec![0; self.imports.names.len() * TABLE.entry as usize]);
        let rest = image.rest_of_page(REST);
        self.fill_in(&mut image, &read_only, &code, table);
        let names = wishes.names.then(|| self.write_names(&mut image, &code));
        write_head(&mut image, &read_only, &code, [dynamic, table, rest]);
        // Whatever the program consists of tells it apart from any other.
        let identity = blake3::hash(&image.bytes);
        let place = (read_only.identity.offset + read_only.identity.size) as usize - IDENTITY_SIZE;
        image.bytes[place..][..IDENTITY_SIZE].copy_from_slice(&identity.as_bytes()[..IDENTITY_SIZE]);

        let mut codes = vec![None; self.functions.all().len()];
        let ends = self.runs[1..].iter().map(|next| code.addresses[*next]).chain([code.free.start]);
        for (function, end) in self.runs.iter().zip(ends) {
            let begin = code.addresses[*function];
            codes[*function] = Some(Spot { entry: begin, code: begin, room: end - begin });
        }
        let jump = |import: &Option<usize>| import.map(|import| code.jump(import));
        Program {
            bytes: image.bytes,
            codes,
            jumps: self.jumps.iter().map(jump).collect(),
            free: code.free,
            shift: code.text.address - code.text.offset,
            names,
            identity: place,
        }
    }

    fn write_read_only(&self, image: &mut Image) -> ReadOnly {
        let Imports { symbols, versions, needed_versions, with_versions, strings, names, .. } = &self.imports;
        let sections = ReadOnly {
            loader: image.add(INTERP, LOADER),
            identity: image.add(IDENTITY, &empty_note()),
            exports: image.add(EXPORTS, &no_exports(symbols.len() as u32)),
            imports: image.add(IMPORTS, bytes_of_slice(symbols)),
            versions: image.add(VERSIONS, bytes_of_slice(versions)),
            needed_versions: (*with_versions > 0).then(|| image.add(NEEDED_VERSIONS, needed_versions)),
            strings: image.add(IMPORT_STRINGS, &strings.0),
            relocations: image.add(RELOCATIONS, &vec![0; names.len() * RELOCATIONS.entry as usize]),
        };
        // One symbol is not for everybody: the empty one.
        image.refer(sections.imports, sections.strings, 1);
        for table in [sections.exports, sections.versions, sections.relocations] {
            image.refer(table, sections.imports, 0);
        }
        if let Some(needed) = sections.needed_versions {
            image.refer(needed, sections.strings, *with_versions);
        }
        sections
    }

    fn write_code(&self, image: &mut Image, with_room: bool) -> Code {
        let jumps = image.add(JUMPS, &JUMP.repeat(self.imports.names.len()));
        image.align(CODE, BETWEEN);
        let begin = image.bytes.len();
        image.bytes.extend_from_slice(&BEGIN);
        let mut addresses = vec![0; self.functions.all().len()];
        for function in &self.runs {
            image.align(CODE, BETWEEN);
            addresses[*function] = image.address();
            image.bytes.extend_from_slice(self.functions.code_of(*function));
        }
        let mut free = image.address()..image.address();
        if with_room {
            image.align(CODE, BETWEEN);
            free.start = image.address();
            let room = ((image.bytes.len() - begin) / ROOM_PART).max(LEAST_ROOM);
            image.bytes.resize(image.bytes.len() + room, BETWEEN);
            image.align(CODE, BETWEEN);
            free.end = image.address();
        }
        Code { jumps, text: image.section(TEXT, begin), addresses, free }
    }

    /// What the loader has to know.
    fn write_dynamic(&self, image: &mut Image, read_only: &ReadOnly) -> Place {
        let ReadOnly { exports, imports, versions, needed_versions, strings, relocations, .. } = read_only;
        let mut told: Vec<(i64, u64)> = self.imports.libraries.iter().map(|name| (DT_NEEDED, (*name).into())).collect();
        told.extend([
            (DT_GNU_HASH, exports.address),
            (DT_STRTAB, strings.address),
            (DT_SYMTAB, imports.address),
            (DT_STRSZ, strings.size),
            (DT_SYMENT, IMPORTS.entry),
            // The loader itself puts something here that debuggers look for.
            (DT_DEBUG, 0),
            (DT_RELA, relocations.address),
            (DT_RELASZ, relocations.size),
            (DT_RELAENT, RELOCATIONS.entry),
            (DT_FLAGS, DF_BIND_NOW.into()),
            (DT_FLAGS_1, (DF_1_NOW | DF_1_PIE).into()),
            (DT_VERSYM, versions.address),
        ]);
        if let Some(needed) = needed_versions {
            told.extend([(DT_VERNEED, needed.address), (DT_VERNEEDNUM, self.imports.with_versions.into())]);
        }
        told.push((DT_NULL, 0));
        let entry = |(tag, value): &(i64, u64)| Dyn64 { d_tag: I64::new(LE, *tag), d_val: U64::new(LE, *value) };
        let place = image.add(DYNAMIC, bytes_of_slice(&told.iter().map(entry).collect::<Vec<Dyn64<LE>>>()));
        image.refer(place, *strings, 0);
        place
    }

    /// Writes down in the code and for the loader where everything lies, which is only known now.
    fn fill_in(&self, image: &mut Image, read_only: &ReadOnly, code: &Code, table: Place) {
        let shift = code.text.address - code.text.offset;
        let bytes = &mut image.bytes;
        connect(bytes, shift, code.text.address + TO_FIRST, code.addresses[self.start]);
        connect(bytes, shift, code.text.address + TO_RUNS_ALL, code.jump(0));
        for function in &self.runs {
            for call in self.functions.calls_of(*function) {
                let own = self.functions.with_name(call.to).map(|function| code.addresses[function]);
                let to = own.or_else(|| self.jumps[call.to as usize].map(|import| code.jump(import)));
                let address = code.addresses[*function] + u64::from(call.at);
                connect(bytes, shift, address, to.expect("every call was looked up"));
            }
        }
        for import in 0..self.imports.names.len() {
            let entry = table.address + import as u64 * TABLE.entry;
            connect(&mut image.bytes, shift, code.jump(import) + TO_ENTRY, entry);
            let relocation = Rela64 {
                r_offset: U64::new(LE, entry),
                // The empty symbol comes before all others.
                r_info: U64::new(LE, (import as u64 + 1) << 32 | u64::from(R_X86_64_GLOB_DAT)),
                r_addend: I64::new(LE, 0),
            };
            image.replace(read_only.relocations.offset + import as u64 * RELOCATIONS.entry, &relocation);
        }
    }

    /// Lists the names of all functions with their places.
    fn write_names(&self, image: &mut Image, code: &Code) -> Names {
        let mut strings = Strings::default();
        let mut symbols: Vec<Sym64<LE>> = vec![Sym64::default()];
        let mut by_function = vec![0; self.functions.all().len()];
        let symbol = |name: u32, seen: u8, section: u16, address: u64, size: usize| Sym64 {
            st_name: U32::new(LE, name),
            st_info: seen << 4 | STT_FUNC,
            st_other: STV_DEFAULT,
            st_shndx: U16::new(LE, section),
            st_value: U64::new(LE, address),
            st_size: U64::new(LE, size as u64),
        };
        let text = code.text.number as u16;
        let mut own = 1;
        // Those that only the crate itself can see have to come first.
        for exported in [false, true] {
            for function in self.runs.iter().filter(|function| self.functions.all()[**function].exported == exported) {
                let name = strings.add(&[self.functions.name_of(*function)]);
                let seen = if exported { STB_GLOBAL } else { STB_LOCAL };
                by_function[*function] = symbols.len() as u32;
                let size = self.functions.code_of(*function).len();
                symbols.push(symbol(name, seen, text, code.addresses[*function], size));
            }
            if !exported {
                own = symbols.len() as u32;
            }
        }
        symbols.push(symbol(strings.add(&["_start"]), STB_GLOBAL, text, code.text.address, BEGIN.len()));
        for (name, version) in &self.imports.names {
            let name = match version {
                Some(version) => strings.add(&[name, "@", version]),
                None => strings.add(&[name]),
            };
            symbols.push(symbol(name, STB_GLOBAL, SHN_UNDEF, 0, 0));
        }
        let symbols = image.add(SYMBOLS, bytes_of_slice(&symbols));
        let strings = image.add(STRINGS, &strings.0);
        image.refer(symbols, strings, own);
        Names { begin: symbols.offset, by_function }
    }
}

impl Code {
    /// The address of the jump that leads to an import.
    fn jump(&self, import: usize) -> u64 {
        self.jumps.address + import as u64 * JUMPS.entry
    }
}

/// Writes how far it is from behind the four bytes at `address` to another place. `shift` says how much further on code
/// lies in memory than in the file.
fn connect(file: &mut [u8], shift: u64, address: u64, to: u64) {
    let distance = to.wrapping_sub(address + 4) as i64;
    let distance = i32::try_from(distance).expect("a program is smaller than two gigabytes");
    file[(address - shift) as usize..][..4].copy_from_slice(&distance.to_le_bytes());
}

const IDENTITY_SIZE: usize = 20;

/// A note that will tell this program from all others.
fn empty_note() -> Vec<u8> {
    let owner = *b"GNU\0";
    let sizes_and_kind = [owner.len() as u32, IDENTITY_SIZE as u32, NT_GNU_BUILD_ID].map(u32::to_le_bytes);
    [sizes_and_kind.as_flattened(), &owner, &[0; IDENTITY_SIZE]].concat()
}

/// The table in which others would look for what the program offers, with nothing in it. It has a single row and a filter
/// that lets no name through.
fn no_exports(symbols: u32) -> Vec<u8> {
    let (rows, filters, shift) = (1u32, 1u32, 0u32);
    let head = [rows, symbols, filters, shift].map(u32::to_le_bytes);
    [head.as_flattened(), &0u64.to_le_bytes(), &0u32.to_le_bytes()].concat()
}

/// Writes the beginning of the file, which says where everything else is.
fn write_head(image: &mut Image, read_only: &ReadOnly, code: &Code, [dynamic, table, rest]: [Place; 3]) {
    // Memory is protected in whole pages, so the rest of the last one belongs to what the loader fills in.
    let with_rest = |segment: ProgramHeader64<LE>| {
        let size = rest.address + rest.size - dynamic.address;
        ProgramHeader64 { p_memsz: U64::new(LE, size), ..segment }
    };
    let stack = ProgramHeader64 { p_type: U32::new(LE, PT_GNU_STACK), ..segment(0, PF_R | PF_W, 16, NOWHERE, NOWHERE) };
    let segments: [ProgramHeader64<LE>; SEGMENTS] = [
        segment(PT_PHDR, PF_R, 8, SEGMENT_LIST, SEGMENT_LIST),
        segment(PT_INTERP, PF_R, 1, read_only.loader, read_only.loader),
        segment(PT_LOAD, PF_R, PAGE, NOWHERE, read_only.relocations),
        segment(PT_LOAD, PF_R | PF_X, PAGE, code.jumps, code.text),
        with_rest(segment(PT_LOAD, PF_R | PF_W, PAGE, dynamic, table)),
        segment(PT_DYNAMIC, PF_R | PF_W, 8, dynamic, dynamic),
        segment(PT_NOTE, PF_R, 4, read_only.identity, read_only.identity),
        stack,
        with_rest(segment(PT_GNU_RELRO, PF_R, 1, dynamic, table)),
    ];
    let (sections, count, names) = image.list_sections();
    let ident = Ident {
        magic: ELFMAG,
        class: ELFCLASS64,
        data: ELFDATA2LSB,
        version: EV_CURRENT,
        os_abi: ELFOSABI_SYSV,
        abi_version: 0,
        padding: [0; 7],
    };
    let header = FileHeader64 {
        e_ident: ident,
        e_type: U16::new(LE, ET_DYN),
        e_machine: U16::new(LE, EM_X86_64),
        e_version: U32::new(LE, EV_CURRENT.into()),
        e_entry: U64::new(LE, code.text.address),
        e_phoff: U64::new(LE, SEGMENT_LIST.offset),
        e_shoff: U64::new(LE, sections),
        e_flags: U32::new(LE, 0),
        e_ehsize: U16::new(LE, size_of::<FileHeader64<LE>>() as u16),
        e_phentsize: U16::new(LE, size_of::<ProgramHeader64<LE>>() as u16),
        e_phnum: U16::new(LE, SEGMENTS as u16),
        e_shentsize: U16::new(LE, size_of::<SectionHeader64<LE>>() as u16),
        e_shnum: U16::new(LE, count),
        e_shstrndx: U16::new(LE, names),
    };
    image.replace(0, &header);
    image.bytes[SEGMENT_LIST.offset as usize..][..SEGMENT_LIST.size as usize]
        .copy_from_slice(bytes_of_slice(&segments));
}

/// The very beginning of the file.
const NOWHERE: Place = Place { number: 0, offset: 0, address: 0, size: 0 };
