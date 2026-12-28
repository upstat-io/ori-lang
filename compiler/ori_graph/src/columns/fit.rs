//! Whether columns fit each other.

use std::fmt::Debug;

use super::{Column, Holds, column};
use crate::NONE;

/// Numbers of rows stay below this, so the highest bit of a number or of a difference says all that has to be known.
const MOST_ROWS: usize = 1 << 31;

impl<T: Copy + Into<usize> + Debug> Column<T> {
    /// How many rows its table has if the column is so long.
    #[inline(always)]
    pub(crate) fn rows(&self, length: usize) -> usize {
        length.saturating_sub(usize::from(matches!(self.holds, Holds::Start(_))))
    }

    /// Whether the column is as long as its table, and every number in it that stands for a row is that of one. `rows` says
    /// how many each table has, and `divided` how far the columns before this one have divided them.
    #[inline(always)]
    pub(crate) fn fits(&self, bytes: &[u8], rows: &[usize], divided: &mut [usize]) -> bool {
        let length = bytes.len() / self.size;
        let is_whole = self.rows(length) == rows[self.table.into()] && length < MOST_ROWS;
        let numbers = || column::<u32>(bytes).expect("whatever stands for a row is 32 bits wide");
        is_whole
            && match self.holds {
                Holds::Property | Holds::Depends => true,
                Holds::Row(of) => are_below(numbers(), rows[of.into()], 0),
                // Counted up by one, a missing number is zero.
                Holds::RowOrNone(of) => are_below(numbers(), rows[of.into()] + 1, 1),
                Holds::Start(of) => match numbers() {
                    starts @ [first, .., last] | starts @ [first @ last] => {
                        let begin = std::mem::replace(&mut divided[of.into()], *last as usize);
                        *first as usize == begin && are_ascending(starts)
                    }
                    [] => false,
                },
            }
    }

    /// If the column divides a table, whether that has been divided to its end.
    #[inline(always)]
    pub(crate) fn covers(&self, rows: &[usize], divided: &[usize]) -> bool {
        match self.holds {
            Holds::Start(of) => divided[of.into()] == rows[of.into()],
            _ => true,
        }
    }

    /// What is wrong with a column that does not fit.
    fn wrong(&self, bytes: &[u8], rows: &[usize]) -> String {
        let Column { name, table, .. } = self;
        let (found, wanted) = (self.rows(bytes.len() / self.size), rows[(*table).into()]);
        if found != wanted {
            return format!("the columns of {table:?} differ in length: {name} has {found} rows instead of {wanted}");
        }
        let numbers = column::<u32>(bytes).unwrap_or_default();
        let beyond = |of: T, may_be_missing: bool| {
            let limit = rows[of.into()];
            let wrong = numbers.iter().find(|n| **n as usize >= limit && !(may_be_missing && **n == NONE));
            wrong.map(|wrong| format!("{name} points at {wrong}, and there are only {limit}"))
        };
        let wrong = match self.holds {
            Holds::Property | Holds::Depends => None,
            Holds::Row(of) => beyond(of, false),
            Holds::RowOrNone(of) => beyond(of, true),
            Holds::Start(_) if numbers.is_sorted() => Some(format!("{name} begins at the wrong place")),
            Holds::Start(_) => Some(format!("{name} goes backwards")),
        };
        wrong.unwrap_or_else(|| format!("{name} has too many rows"))
    }
}

/// What is wrong with tables of which something does not fit.
#[cold]
pub(crate) fn wrong<T: Copy + Into<usize> + Debug>(columns: &[Column<T>], bytes: &[&[u8]], rows: &[usize]) -> String {
    let mut divided = vec![0; rows.len()];
    for (column, bytes) in columns.iter().zip(bytes) {
        if !column.fits(bytes, rows, &mut divided) {
            return column.wrong(bytes, rows);
        }
    }
    let short = columns.iter().find(|column| !column.covers(rows, &divided));
    short.map_or_else(String::new, |column| format!("{} does not cover its table", column.name))
}

/// Whether all numbers are below a limit after something has been added to them. Nothing is asked in between, so the
/// processor does many at once.
#[inline]
fn are_below(numbers: &[u32], limit: usize, added: u32) -> bool {
    let last = (limit as u32).wrapping_sub(1);
    // Up to the last one, neither the number nor its distance from there has the highest bit. Behind it, one of them does.
    let all = numbers.iter().map(|n| n.wrapping_add(added)).fold(0, |bits, n| bits | n | last.wrapping_sub(n));
    all < 1 << 31
}

/// Whether no number is smaller than the one before it.
#[inline]
fn are_ascending(numbers: &[u32]) -> bool {
    let pairs = numbers.iter().zip(&numbers[1..]);
    pairs.fold(0, |bits, (one, next)| bits | one | next.wrapping_sub(*one)) < 1 << 31
}
