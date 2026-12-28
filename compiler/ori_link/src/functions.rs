//! The machine code of a crate, with every function and every call under a number.

use crate::names::Names;

/// Where what belongs to a function begins and ends in a list that holds the same for all of them.
type Stretch = [u32; 2];

/// A function of the crate.
#[derive(Clone, Copy)]
pub(crate) struct Function {
    /// The number of its name.
    pub name: u32,
    /// Whether other files can see it.
    pub exported: bool,
    code: Stretch,
    calls: Stretch,
}

/// The place of an address in the code of a function.
#[derive(Clone, Copy)]
pub(crate) struct Call {
    /// Where the four bytes begin that tell how far it is from behind them to what is called.
    pub at: u32,
    /// The number of the name that is called.
    pub to: u32,
}

/// The functions of a crate, in the order in which they were added, and what they call.
#[derive(Default)]
pub struct Functions {
    names: Names,
    /// By name: the first function of the crate that has it. Any other name belongs to something from elsewhere.
    by_name: Vec<Option<u32>>,
    all: Vec<Function>,
    code: Vec<u8>,
    calls: Vec<Call>,
}

impl Functions {
    /// Adds a function. `calls` tells where addresses belong in its code, and what the linker calls the functions there.
    pub fn add<'n>(
        &mut self,
        name: &str,
        exported: bool,
        code: &[u8],
        calls: impl IntoIterator<Item = (u32, &'n str)>,
    ) {
        let name = self.names.number(name);
        let (code, calls) = (append(&mut self.code, code), self.add_calls(calls));
        self.push(Function { name, exported, code, calls });
    }

    /// Adds the functions of another part of the crate.
    pub fn append(&mut self, part: &Functions) {
        let names = self.names.add_all(&part.names);
        let ([code, _], [calls, _]) = (
            append(&mut self.code, &part.code),
            extend(&mut self.calls, part.calls.iter().map(|call| Call { to: names[call.to as usize], ..*call })),
        );
        for function in &part.all {
            self.push(Function {
                name: names[function.name as usize],
                exported: function.exported,
                code: function.code.map(|at| at + code),
                calls: function.calls.map(|at| at + calls),
            });
        }
    }

    /// Gives other code to a function that is there already.
    pub fn replace<'n>(&mut self, function: usize, code: &[u8], calls: impl IntoIterator<Item = (u32, &'n str)>) {
        let (code, calls) = (append(&mut self.code, code), self.add_calls(calls));
        self.all[function] = Function { code, calls, ..self.all[function] };
    }

    fn add_calls<'n>(&mut self, calls: impl IntoIterator<Item = (u32, &'n str)>) -> Stretch {
        let names = &mut self.names;
        extend(&mut self.calls, calls.into_iter().map(|(at, to)| Call { at, to: names.number(to) }))
    }

    fn push(&mut self, function: Function) {
        self.by_name.resize(self.names.len(), None);
        self.by_name[function.name as usize].get_or_insert(self.all.len() as u32);
        self.all.push(function);
    }

    /// A name that two functions have. Nobody could tell which of them is called.
    pub fn ambiguous(&self) -> Option<&str> {
        let is_first = |(at, function): &(usize, &Function)| self.with_name(function.name) == Some(*at);
        let other = self.all.iter().enumerate().find(|function| !is_first(function));
        other.map(|(_, function)| self.names.get(function.name))
    }

    /// The function of the crate that the linker knows under this name.
    pub fn find(&self, name: &str) -> Option<usize> {
        self.names.find(name).and_then(|name| self.with_name(name))
    }

    pub(crate) fn all(&self) -> &[Function] {
        &self.all
    }

    pub(crate) fn names(&self) -> &Names {
        &self.names
    }

    pub(crate) fn name_of(&self, function: usize) -> &str {
        self.names.get(self.all[function].name)
    }

    /// The function of the crate that has a name, given by its number.
    pub(crate) fn with_name(&self, name: u32) -> Option<usize> {
        self.by_name.get(name as usize).copied().flatten().map(|function| function as usize)
    }

    pub(crate) fn code_of(&self, function: usize) -> &[u8] {
        part(&self.code, self.all[function].code)
    }

    pub(crate) fn calls_of(&self, function: usize) -> &[Call] {
        part(&self.calls, self.all[function].calls)
    }

    /// For each function, whether it is one of the first, or one of them calls it, directly or not.
    pub(crate) fn reached(&self, first: impl IntoIterator<Item = usize>) -> Vec<bool> {
        let mut is_reached = vec![false; self.all.len()];
        let mut open: Vec<usize> = first.into_iter().collect();
        while let Some(function) = open.pop() {
            if !std::mem::replace(&mut is_reached[function], true) {
                open.extend(self.calls_of(function).iter().filter_map(|call| self.with_name(call.to)));
            }
        }
        is_reached
    }
}

fn append<T: Copy>(all: &mut Vec<T>, new: &[T]) -> Stretch {
    extend(all, new.iter().copied())
}

fn extend<T>(all: &mut Vec<T>, new: impl Iterator<Item = T>) -> Stretch {
    let begin = all.len();
    all.extend(new);
    [begin, all.len()].map(|at| u32::try_from(at).expect("a program is smaller than two gigabytes"))
}

fn part<T>(all: &[T], [begin, end]: Stretch) -> &[T] {
    &all[begin as usize..end as usize]
}

#[cfg(test)]
mod tests {
    use super::Functions;

    /// A function by its name, its code, and what it calls from which place on.
    type Entry = (&'static str, &'static [u8], &'static [(u32, &'static str)]);

    const ALL: [Entry; 5] = [
        ("main", &[1, 2, 3], &[(1, "b"), (2, "puts")]),
        ("a", &[], &[]),
        ("b", &[4], &[(0, "c"), (0, "puts"), (0, "main")]),
        ("c", &[5, 6], &[(0, "exit")]),
        ("d", &[7], &[(0, "a")]),
    ];

    fn functions(all: &[Entry]) -> Functions {
        let mut functions = Functions::default();
        for (name, code, calls) in all {
            functions.add(name, *name == "main", code, calls.iter().copied());
        }
        functions
    }

    /// What is known of a function without its number: its name, whether others can call it, its code, and what it calls
    /// from which place on. Of that, whatever is among the functions has a number.
    type Told<'f> = (&'f str, bool, &'f [u8], Vec<(u32, &'f str, Option<usize>)>);

    fn told(functions: &Functions) -> Vec<Told<'_>> {
        let calls = |at| functions.calls_of(at).iter();
        let told = |(at, call): (u32, u32)| (at, functions.names().get(call), functions.with_name(call));
        let all = functions.all().iter().enumerate();
        all.map(|(at, function)| {
            let calls = calls(at).map(|call| told((call.at, call.to))).collect();
            (functions.name_of(at), function.exported, functions.code_of(at), calls)
        })
        .collect()
    }

    #[test]
    fn it_makes_no_difference_in_which_parts_functions_come() {
        let whole = functions(&ALL);
        for size in 1..=ALL.len() {
            let mut together = Functions::default();
            ALL.chunks(size).for_each(|part| together.append(&functions(part)));
            assert_eq!(told(&together), told(&whole), "{size} functions in each part");
            assert_eq!(together.reached([0]), [true, false, true, true, false]);
        }
    }

    #[test]
    fn a_function_can_get_other_code() {
        let mut functions = functions(&ALL);
        functions.replace(2, &[8, 9], [(1, "d"), (1, "new")]);
        assert_eq!(functions.code_of(2), [8, 9]);
        assert_eq!(told(&functions)[2].3, [(1, "d", Some(4)), (1, "new", None)]);
        assert_eq!(functions.reached([0]), [true, true, true, false, true]);
        let others = |functions: &Functions| [0, 1, 3, 4].map(|at| functions.code_of(at).to_vec());
        assert_eq!(others(&functions), others(&self::functions(&ALL)));
    }

    #[test]
    fn two_functions_of_one_name_are_noticed() {
        let twice = [ALL[0], ALL[3], ALL[1], ALL[3], ALL[1]];
        for size in 1..=twice.len() {
            let mut together = Functions::default();
            twice.chunks(size).for_each(|part| together.append(&functions(part)));
            assert_eq!(together.ambiguous(), Some("c"), "{size} functions in each part");
        }
        assert_eq!(functions(&ALL).ambiguous(), None);
    }
}
