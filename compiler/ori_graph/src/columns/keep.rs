//! Tables without some of their rows.

use std::marker::PhantomData;

use super::{Cell, Column, Holds};
use crate::NONE;

/// Which rows of some tables stay when others go. All of them do, until something else is said about a table. `T` names
/// the tables.
#[derive(Debug)]
pub struct Kept<T> {
    tables: Vec<Stays>,
    of: PhantomData<T>,
}

/// Which rows of a table stay. Both columns are empty if all of them do.
#[derive(Clone, Default, Debug)]
struct Stays {
    rows: Vec<bool>,
    /// By row, and once more for the end: how many of those before it stay. If the row itself stays, that is its new
    /// number.
    before: Vec<u32>,
}

impl<T> Default for Kept<T> {
    fn default() -> Self {
        Kept { tables: vec![], of: PhantomData }
    }
}

impl<T: Copy + Into<usize>> Kept<T> {
    /// From here on, all rows of all tables stay.
    pub fn clear(&mut self) {
        for table in &mut self.tables {
            table.rows.clear();
            table.before.clear();
        }
    }

    /// Says about each row of a table whether it stays.
    pub fn set(&mut self, table: T, rows: impl IntoIterator<Item = bool>) {
        let at = table.into();
        self.tables.resize(self.tables.len().max(at + 1), Stays::default());
        let table = &mut self.tables[at];
        table.rows.clear();
        table.rows.extend(rows);
        table.before.clear();
        table.before.push(0);
        let mut count = 0;
        table.before.extend(table.rows.iter().map(|stays| {
            count += u32::from(*stays);
            count
        }));
    }

    /// What is known about a table if some of its rows may go.
    fn of(&self, table: T) -> Option<&Stays> {
        self.tables.get(table.into()).filter(|table| !table.before.is_empty())
    }

    /// The elements of a column that belong to rows that stay. If the column has one more at its end, that stays too.
    pub(crate) fn select<C>(&self, table: T, column: impl IntoIterator<Item = C>) -> impl Iterator<Item = C> {
        let rows = self.of(table).map_or(&[][..], |table| &table.rows);
        column.into_iter().enumerate().filter(|(row, _)| rows.get(*row) != Some(&false)).map(|(_, cell)| cell)
    }

    /// The new number of a row, or [`NONE`] if it goes.
    pub(crate) fn number(&self, table: T, row: u32) -> u32 {
        match self.of(table) {
            Some(table) if row != NONE => {
                if table.rows[row as usize] {
                    table.before[row as usize]
                } else {
                    NONE
                }
            }
            _ => row,
        }
    }

    /// Where the rows begin that began at `start` before.
    fn start(&self, table: T, start: u32) -> u32 {
        self.of(table).map_or(start, |table| table.before[start as usize])
    }
}

impl<T: Copy + Into<usize>> Column<T> {
    /// The column without the rows that go, with the new numbers of the rows that it stands for. If nothing changes in it,
    /// that is the old one, and `new` stays empty. A column whose meaning depends on the row has to stand in `new` already.
    #[inline]
    pub(crate) fn keep<'n, C: Cell<T>>(&self, old: &'n [C], new: &'n mut Vec<C>, kept: &Kept<T>) -> &'n [C] {
        let changes = |of: T| kept.of(of).is_some();
        let own = kept.select(self.table, old.iter().copied());
        match self.holds {
            Holds::Depends => {}
            Holds::Row(of) | Holds::RowOrNone(of) if changes(of) => {
                new.extend(own.map(|cell| cell.renumber(|row| kept.number(of, row))));
            }
            Holds::Start(of) if changes(of) => {
                new.extend(own.map(|cell| cell.renumber(|row| kept.start(of, row))));
            }
            _ if changes(self.table) => new.extend(own),
            _ => return old,
        }
        new
    }
}
