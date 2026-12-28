//! An ELF object file for another linker.
//!
//! What a program can run from its start on lies in one section. Every other function has a section of its own, so that
//! the linker can leave it out if nobody calls it, along with everything that only it would have called. What is only
//! called by code that never runs is not written at all.

use object::write::{Object, Relocation, StandardSection, Symbol, SymbolId, SymbolSection};
use object::{
    Architecture, BinaryFormat, Endianness, RelocationFlags, SectionKind, SymbolFlags, SymbolKind, SymbolScope,
};

use crate::Functions;

/// An object file with all functions that anybody can call, or with those that nobody calls as well. `start` is the one
/// that a program begins with.
pub fn object(functions: &Functions, start: &str, with_unused: bool) -> Vec<u8> {
    let names = functions.names();
    let runs_from_start = functions.reached(functions.find(start));
    let wanted = functions.all().iter().enumerate().filter(|(_, function)| function.exported || with_unused);
    let is_needed = functions.reached(wanted.map(|(at, _)| at));

    let mut file = Object::new(BinaryFormat::Elf, Architecture::X86_64, Endianness::Little);
    let text = file.section_id(StandardSection::Text);
    let mut symbols: Vec<Option<SymbolId>> = vec![None; names.len()];
    let mut places = vec![];
    for (at, function) in functions.all().iter().enumerate().filter(|(at, _)| is_needed[*at]) {
        let name = functions.name_of(at);
        let section = if runs_from_start[at] {
            text
        } else {
            file.add_section(vec![], format!(".text.{name}").into_bytes(), SectionKind::Text)
        };
        let code = functions.code_of(at);
        let begin = file.append_section_data(section, code, 16);
        // Other object files may only call what is exported.
        let scope = if function.exported { SymbolScope::Dynamic } else { SymbolScope::Compilation };
        let symbol = symbol(name, scope, SymbolSection::Section(section));
        let symbol = Symbol { value: begin, size: code.len() as u64, ..symbol };
        symbols[function.name as usize] = Some(file.add_symbol(symbol));
        places.push((at, section, begin));
    }
    for (function, section, begin) in places {
        for call in functions.calls_of(function) {
            let symbol = *symbols[call.to as usize].get_or_insert_with(|| {
                file.add_symbol(symbol(names.get(call.to), SymbolScope::Unknown, SymbolSection::Undefined))
            });
            // The distance counts from behind the four bytes that hold it.
            let flags = RelocationFlags::Elf { r_type: object::elf::R_X86_64_PLT32 };
            let relocation = Relocation { offset: begin + u64::from(call.at), symbol, addend: -4, flags };
            file.add_relocation(section, relocation).expect("ELF has this kind of relocation");
        }
    }
    // Its presence alone says that nothing on the stack is ever run.
    file.add_section(vec![], b".note.GNU-stack".to_vec(), SectionKind::Other);
    file.write().expect("everything in the file refers to something in it")
}

fn symbol(name: &str, scope: SymbolScope, section: SymbolSection) -> Symbol {
    Symbol {
        name: name.as_bytes().to_vec(),
        value: 0,
        size: 0,
        kind: SymbolKind::Text,
        scope,
        weak: false,
        section,
        flags: SymbolFlags::None,
    }
}
