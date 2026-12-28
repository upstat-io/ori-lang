//! Names, each of them once and under a number.

use std::hash::BuildHasher;

use hashbrown::HashTable;
use hashbrown::hash_table::Entry;
use rustc_hash::FxBuildHasher;

/// Names in the order in which they came. The number of a name is its place among them.
#[derive(Default)]
pub struct Names {
    /// All of them, one after another.
    text: String,
    /// By name: where it ends, and the next one begins.
    ends: Vec<u32>,
    /// By name, so that no name is hashed a second time.
    hashes: Vec<u64>,
    numbers: HashTable<u32>,
}

impl Names {
    pub fn len(&self) -> usize {
        self.ends.len()
    }

    pub fn get(&self, number: u32) -> &str {
        nth(&self.text, &self.ends, number)
    }

    /// The number of a name, if it is here.
    pub fn find(&self, name: &str) -> Option<u32> {
        self.numbers.find(hash(name), |number| self.get(*number) == name).copied()
    }

    /// The number of a name, which is added if it is not here yet.
    pub fn number(&mut self, name: &str) -> u32 {
        self.number_with(name, hash(name))
    }

    /// Adds what is missing here of other names. Gives for each of them the number that it has here.
    pub fn add_all(&mut self, others: &Names) -> Vec<u32> {
        let others = others.hashes.iter().enumerate().map(|(at, hash)| (others.get(at as u32), *hash));
        others.map(|(name, hash)| self.number_with(name, hash)).collect()
    }

    fn number_with(&mut self, name: &str, hash: u64) -> u32 {
        let Names { text, ends, hashes, numbers } = self;
        let is_it = |number: &u32| nth(text, ends, *number) == name;
        match numbers.entry(hash, is_it, |number| hashes[*number as usize]) {
            Entry::Occupied(found) => *found.get(),
            Entry::Vacant(free) => {
                let number = ends.len() as u32;
                free.insert(number);
                text.push_str(name);
                ends.push(text.len() as u32);
                hashes.push(hash);
                number
            }
        }
    }
}

fn nth<'t>(text: &'t str, ends: &[u32], number: u32) -> &'t str {
    let begin = if number == 0 { 0 } else { ends[number as usize - 1] };
    &text[begin as usize..ends[number as usize] as usize]
}

fn hash(name: &str) -> u64 {
    FxBuildHasher.hash_one(name)
}

#[cfg(test)]
mod tests {
    use super::Names;

    #[test]
    fn every_name_is_here_once() {
        let mut names = Names::default();
        // More of them than the first tables have room for.
        let texts: Vec<String> = (0..1_000).map(|number| "x".repeat(number % 7) + &number.to_string()).collect();
        for _ in 0..2 {
            for (number, text) in texts.iter().enumerate() {
                assert_eq!(names.number(text), number as u32);
            }
        }
        assert_eq!(names.len(), texts.len());
        for (number, text) in texts.iter().enumerate() {
            assert_eq!((names.get(number as u32), names.find(text)), (text.as_str(), Some(number as u32)));
        }
        assert_eq!(names.find("another"), None);
        // The empty name is one like any other.
        assert_eq!((names.number(""), names.get(1_000)), (1_000, ""));
    }

    #[test]
    fn names_of_others_get_the_numbers_that_they_have_here() {
        let names = |texts: &[&str]| {
            let mut names = Names::default();
            texts.iter().for_each(|text| _ = names.number(text));
            names
        };
        let mut all = names(&["a", "b", "c"]);
        assert_eq!(all.add_all(&names(&["d", "b", "", "a"])), [3, 1, 4, 0]);
        assert_eq!((0..5).map(|number| all.get(number)).collect::<Vec<_>>(), ["a", "b", "c", "d", ""]);
    }
}
