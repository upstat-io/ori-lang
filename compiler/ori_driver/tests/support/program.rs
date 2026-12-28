//! Looks into a program: whether it is made of the functions in an object file, wherever their code lies.

use std::collections::HashMap;

use object::read::elf::ElfFile64;
use object::{Object, ObjectSection, ObjectSymbol, ObjectSymbolTable, RelocationTarget, SymbolKind};

/// The first byte of a jump to code that has moved. The distance follows it.
const GO_ON: u8 = 0xe9;
/// The first two bytes of a jump into a library. The distance to the address of its goal follows them.
const INTO_LIBRARY: [u8; 2] = [0xff, 0x25];

struct Program<'p> {
    file: ElfFile64<'p>,
    /// The program's own functions by address.
    functions: HashMap<u64, &'p str>,
    /// What the loader writes to which address.
    imports: HashMap<u64, &'p str>,
}

impl<'p> Program<'p> {
    fn read(bytes: &'p [u8]) -> Program<'p> {
        let file: ElfFile64 = ElfFile64::parse(bytes).unwrap();
        let own = file.symbols().filter(|symbol| symbol.is_definition() && symbol.kind() == SymbolKind::Text);
        let functions = own.map(|symbol| (symbol.address(), symbol.name().unwrap())).collect();
        let table = file.dynamic_symbol_table().unwrap();
        let import = |(address, relocation): (u64, object::Relocation)| match relocation.target() {
            RelocationTarget::Symbol(symbol) => Some((address, table.symbol_by_index(symbol).unwrap().name().unwrap())),
            _ => None,
        };
        let imports = file.dynamic_relocations().unwrap().filter_map(import).collect();
        Program { file, functions, imports }
    }

    fn at(&self, address: u64, size: usize) -> &'p [u8] {
        let section = self.file.sections().find(|section| {
            let begin = section.address();
            begin != 0 && (begin..begin + section.size()).contains(&address)
        });
        let section = section.unwrap_or_else(|| panic!("there is nothing at {address:#x}"));
        &section.data().unwrap()[(address - section.address()) as usize..][..size]
    }

    /// Where the four bytes at this address lead to.
    fn goal(&self, address: u64) -> u64 {
        let distance = i32::from_le_bytes(self.at(address, 4).try_into().unwrap());
        (address + 4).wrapping_add_signed(distance.into())
    }

    /// Whose code runs if somebody calls this address.
    fn runs(&self, address: u64) -> Option<&'p str> {
        self.functions.get(&address).copied().or_else(|| match self.at(address, 2) {
            [GO_ON, _] => self.functions.get(&self.goal(address + 1)).copied(),
            jump if jump == INTO_LIBRARY => self.imports.get(&self.goal(address + 2)).copied(),
            _ => None,
        })
    }

    /// Whether there is only a jump at this address, to code that has moved.
    fn has_moved(&self, address: u64) -> bool {
        !self.functions.contains_key(&address) && self.at(address, 1) == [GO_ON]
    }
}

/// Fails if a function that can run is not in the program with the code that it has in the object file, or if one of its
/// calls leads to another one than there. Gives how many calls lead to code that has moved.
pub fn check(program: &[u8], object: &[u8]) -> Result<usize, String> {
    let (program, mut moved) = (Program::read(program), 0);
    let object: ElfFile64 = ElfFile64::parse(object).unwrap();
    // The functions that nobody calls have sections of their own.
    let text = object.section_by_name(".text").unwrap();
    let is_there = |name: &str| object.symbols().find(|symbol| symbol.name() == Ok(name));
    for symbol in object.symbols().filter(|symbol| symbol.section_index() == Some(text.index()) && symbol.size() > 0) {
        let name = symbol.name().unwrap();
        let own = symbol.address()..symbol.address() + symbol.size();
        let mut code = text.data().unwrap()[own.start as usize..own.end as usize].to_vec();
        let found = program.file.symbols().find(|found| found.name() == Ok(name) && found.is_definition());
        let found = found.ok_or_else(|| format!("{name} is not in the program"))?;
        if found.size() != symbol.size() {
            return Err(format!("{name} has {} bytes in the program and not {}", found.size(), symbol.size()));
        }
        let mut code_there = program.at(found.address(), code.len()).to_vec();
        for (at, relocation) in text.relocations().filter(|(at, _)| own.contains(at)) {
            let RelocationTarget::Symbol(called) = relocation.target() else { panic!("{relocation:?}") };
            let called = object.symbol_by_index(called).unwrap().name().unwrap();
            let at = (at - own.start) as usize;
            let goal = program.goal(found.address() + at as u64);
            let runs = program.runs(goal);
            if runs != Some(called) {
                return Err(format!("{name} calls {runs:?} and not {called}"));
            }
            moved += usize::from(program.has_moved(goal));
            code[at..at + 4].fill(0);
            code_there[at..at + 4].fill(0);
        }
        if code != code_there {
            return Err(format!("the code of {name} is not the same"));
        }
    }
    is_there("main").map(|_| moved).ok_or_else(|| "the object file has no main".into())
}
