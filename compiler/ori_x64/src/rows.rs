//! Many short lists in one table.

/// Where one of the lists begins and ends.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Rows {
    pub start: u32,
    pub end: u32,
}

impl Rows {
    /// Everything that has been added to a table since it had so many rows.
    pub fn since<T>(start: usize, table: &[T]) -> Rows {
        Rows { start: start as u32, end: table.len() as u32 }
    }

    pub fn of<T>(self, table: &[T]) -> &[T] {
        &table[self.start as usize..self.end as usize]
    }
}

/// Makes room for so many rows that all hold the same.
pub fn fill<T: Clone>(table: &mut Vec<T>, count: usize, with: T) {
    table.clear();
    table.resize(count, with);
}
