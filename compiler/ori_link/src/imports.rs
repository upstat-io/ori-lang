//! What a program takes from libraries, in the tables that tell the loader about it.

use object::LittleEndian as LE;
use object::elf::{
    STB_GLOBAL, STT_FUNC, Sym64, VER_NDX_GLOBAL, VER_NDX_LOCAL, VER_NEED_CURRENT, Vernaux, Verneed, hash,
};
use object::pod::bytes_of;
use object::{U16, U32};

use crate::image::Strings;
use crate::library::Library;
use crate::program::Obstacle;

/// The versions that are asked for of a library, with their numbers.
type Versions<'c> = Vec<(&'c str, u16)>;

#[derive(Default)]
pub struct Imports<'c> {
    /// What the program calls: the name, and the version if there are several of it.
    pub names: Vec<(&'c str, Option<&'c str>)>,
    /// One for each name, behind an empty one.
    pub symbols: Vec<Sym64<LE>>,
    /// For each symbol the number of its version.
    pub versions: Vec<U16<LE>>,
    /// Which versions each library must have, and what they are called.
    pub needed_versions: Vec<u8>,
    /// How many libraries tell versions apart.
    pub with_versions: u32,
    /// The names of the libraries that the program cannot do without.
    pub libraries: Vec<u32>,
    pub strings: Strings,
}

impl<'c> Imports<'c> {
    /// Looks up each name in the first library that offers it.
    pub fn new(names: &[&'c str], libraries: &[Library<'c>]) -> Result<Self, Obstacle> {
        let versions = vec![U16::new(LE, VER_NDX_LOCAL)];
        let mut imports = Imports { versions, symbols: vec![Sym64::default()], ..Imports::default() };
        // By library. Nothing at all of one that is not needed.
        let mut asked: Vec<Option<Versions>> = vec![None; libraries.len()];
        let mut last = VER_NDX_GLOBAL;
        for name in names {
            let offer = |(at, library): (usize, &Library<'c>)| Some((at, library.find(name)?));
            let offered = libraries.iter().enumerate().find_map(offer).filter(|(_, offered)| offered.is_function);
            let (at, offered) = offered.ok_or_else(|| Obstacle::Missing(name.to_string()))?;
            let asked = asked[at].get_or_insert_default();
            let number = offered.version.map_or(VER_NDX_GLOBAL, |version| {
                asked.iter().find(|(known, _)| *known == version).map(|(_, number)| *number).unwrap_or_else(|| {
                    last += 1;
                    asked.push((version, last));
                    last
                })
            });
            imports.add(name, offered.version, number);
        }
        let needed = libraries.iter().zip(&asked).filter_map(|(library, asked)| Some((library, asked.as_ref()?)));
        imports.with_versions = needed.clone().filter(|(_, versions)| !versions.is_empty()).count() as u32;
        let mut left = imports.with_versions;
        for (library, versions) in needed {
            let file = imports.strings.add(&[library.name]);
            imports.libraries.push(file);
            if !versions.is_empty() {
                left -= 1;
                imports.need(file, versions, left == 0);
            }
        }
        Ok(imports)
    }

    fn add(&mut self, name: &'c str, version: Option<&'c str>, number: u16) {
        self.names.push((name, version));
        self.versions.push(U16::new(LE, number));
        self.symbols.push(Sym64 {
            st_name: U32::new(LE, self.strings.add(&[name])),
            st_info: STB_GLOBAL << 4 | STT_FUNC,
            ..Sym64::default()
        });
    }

    /// Adds a library to the table of versions.
    fn need(&mut self, file: u32, versions: &[(&str, u16)], is_last: bool) {
        // Each entry says how far it is to the next one of its kind.
        let step = |is_last: bool, size: usize| U32::new(LE, if is_last { 0 } else { size as u32 });
        let (head, entry) = (size_of::<Verneed<LE>>(), size_of::<Vernaux<LE>>());
        self.needed_versions.extend_from_slice(bytes_of(&Verneed {
            vn_version: U16::new(LE, VER_NEED_CURRENT),
            vn_cnt: U16::new(LE, versions.len() as u16),
            vn_file: U32::new(LE, file),
            vn_aux: U32::new(LE, head as u32),
            vn_next: step(is_last, head + versions.len() * entry),
        }));
        for (at, (version, number)) in versions.iter().enumerate() {
            self.needed_versions.extend_from_slice(bytes_of(&Vernaux {
                vna_hash: U32::new(LE, hash(version.as_bytes())),
                vna_flags: U16::new(LE, 0),
                vna_other: U16::new(LE, *number),
                vna_name: U32::new(LE, self.strings.add(&[version])),
                vna_next: step(at + 1 == versions.len(), entry),
            }));
        }
    }
}
