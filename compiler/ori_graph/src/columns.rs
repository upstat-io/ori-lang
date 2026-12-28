//! Tables made of columns: one array for each property, all of plain numbers.
//!
//! What a column holds is said once, where it is declared, and whoever has to go through all of them goes by that: the file
//! on the disk, the check of a graph, and its description.
#![expect(unsafe_code, reason = "a graph is used where it lies in its file, so bytes are read as numbers in place")]

mod fit;
mod keep;

pub(crate) use fit::wrong;
pub use keep::Kept;

/// A type whose bytes can be written to a file and used in place when the file is opened again.
///
/// # Safety
/// The type must have no padding, no pointers and no destructor, and every byte pattern for which `valid` returns true
/// must be a value of it.
pub unsafe trait Plain: Copy + 'static {
    /// Whether all of these bytes, a whole number of elements, are valid values.
    fn valid(_bytes: &[u8]) -> bool {
        true
    }
}

// SAFETY: every byte pattern is a number.
unsafe impl Plain for u8 {}
// SAFETY: as above.
unsafe impl Plain for u32 {}
// SAFETY: as above.
unsafe impl Plain for u64 {}

/// What the numbers in a column stand for. `T` names the tables.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Holds<T> {
    /// A property of the row itself, such as a kind, a size or a letter.
    Property,
    /// A row of this table.
    Row(T),
    /// The same, or [`crate::NONE`].
    RowOrNone(T),
    /// The first of the rows of this table that belong to the column's own row. The column is one longer than its table: the
    /// last number says where the rows of the last one end. If several columns divide the same table, each goes on where the
    /// one before it has ended.
    Start(T),
    /// The row of a table, and which one that is depends on the column's own row.
    Depends,
}

/// The type of what stands in a column says what it stands for, unless the column says something else.
pub trait Cell<T>: Plain {
    const HOLDS: Holds<T> = Holds::Property;

    /// The same with another number, if it is one that can stand for a row.
    fn renumber(self, _new: impl FnOnce(u32) -> u32) -> Self {
        self
    }
}

impl<T> Cell<T> for u8 {}
impl<T> Cell<T> for u32 {
    #[inline]
    fn renumber(self, new: impl FnOnce(u32) -> u32) -> u32 {
        new(self)
    }
}
impl<T> Cell<T> for u64 {}

/// One column as it was declared.
#[derive(Clone, Copy, Debug)]
pub struct Column<T> {
    pub name: &'static str,
    /// How many bytes each element takes.
    pub size: usize,
    /// The table that it belongs to.
    pub table: T,
    pub holds: Holds<T>,
}

/// The bytes of a column.
pub(crate) fn bytes<T: Plain>(column: &[T]) -> &[u8] {
    // SAFETY: `Plain` types have no padding, so all of their bytes are initialized.
    unsafe { std::slice::from_raw_parts(column.as_ptr().cast(), size_of_val(column)) }
}

/// Reads bytes as a column in place. `None` if they do not fit the type.
pub(crate) fn column<T: Plain>(bytes: &[u8]) -> Option<&[T]> {
    let fits = bytes.len().is_multiple_of(size_of::<T>()) && bytes.as_ptr().addr().is_multiple_of(align_of::<T>());
    // SAFETY: length and alignment are right, and the type itself has checked the bytes.
    (fits && T::valid(bytes))
        .then(|| unsafe { std::slice::from_raw_parts(bytes.as_ptr().cast(), bytes.len() / size_of::<T>()) })
}

/// Declares an enum that can stand in a column: one byte for each element, numbered from 0 without gaps.
macro_rules! column_enum {
    ($(#[$doc:meta])* $name:ident { $($(#[$variant_doc:meta])* $variant:ident,)* }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
        #[repr(u8)]
        pub enum $name { $($(#[$variant_doc])* $variant,)* }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant,)*];
        }

        // SAFETY: one byte, and `valid` only lets the declared numbers pass, which run from 0 without gaps.
        #[expect(unsafe_code, reason = "it stands in columns")]
        unsafe impl $crate::columns::Plain for $name {
            fn valid(bytes: &[u8]) -> bool {
                bytes.iter().all(|b| (*b as usize) < $name::ALL.len())
            }
        }

        impl<T> $crate::columns::Cell<T> for $name {}
    };
}
pub(crate) use column_enum;

/// Declares some tables twice from one list of their columns: an owned form that grows, and a borrowed one that is only read.
///
/// The columns of a table stand together. Behind the type of a column may stand what it holds, if that is not what
/// [`Cell`] says about its type.
macro_rules! columns {
    (
        $(#[$doc:meta])* $owned:ident,
        $(#[$view_doc:meta])* $view:ident,
        $(#[$tables_doc:meta])* $tables:ident {
            $($(#[$table_doc:meta])* $table:ident {
                $($(#[$column_doc:meta])* $name:ident: $ty:ty $(=> $holds:expr)?,)*
            })*
        }
    ) => {
        $(#[$doc])*
        #[derive(Clone, Default, Debug, PartialEq, Eq)]
        pub struct $owned { $($($(#[$column_doc])* pub $name: Vec<$ty>,)*)* }

        $(#[$view_doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $view<'g> { $($($(#[$column_doc])* pub $name: &'g [$ty],)*)* }

        $(#[$tables_doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum $tables { $($(#[$table_doc])* $table,)* }

        impl $tables {
            const COUNT: usize = [$(stringify!($table),)*].len();
            /// Of all tables together.
            const COLUMNS: usize = [$($(stringify!($name),)*)*].len();
        }

        impl From<$tables> for usize {
            fn from(table: $tables) -> usize {
                table as usize
            }
        }

        #[allow(dead_code, reason = "not every set of tables needs all of these")]
        impl $owned {
            pub fn view(&self) -> $view<'_> {
                $view { $($($name: &self.$name,)*)* }
            }

            /// Removes all rows, and keeps the memory for the next ones.
            pub fn clear(&mut self) {
                $($(self.$name.clear();)*)*
            }

            /// Adds the rows of other tables below these.
            pub(crate) fn append(&mut self, other: &$view) {
                $($(self.$name.extend_from_slice(other.$name);)*)*
            }
        }

        #[allow(dead_code, reason = "not every set of tables needs all of these")]
        impl<'g> $view<'g> {
            /// All columns, in the order in which they lie in a file.
            pub const COLUMNS: [$crate::columns::Column<$tables>; { $tables::COLUMNS }] = {
                #[allow(unused_imports, reason = "not every set of tables needs all of these")]
                use {$crate::columns::Holds::*, $tables::*};
                [$($($crate::columns::columns!(@column $tables::$table, $name: $ty $(=> $holds)?),)*)*]
            };

            /// A copy that can grow.
            #[allow(clippy::wrong_self_convention, reason = "with a slice for each column a view is much to hand over")]
            pub fn to_owned(&self) -> $owned {
                $owned { $($($name: self.$name.to_vec(),)*)* }
            }

            /// These tables without the rows that go. A column in which nothing changes stays where it is, and any other is
            /// written to `new`.
            pub(crate) fn keep_rows<'n>(&self, kept: &$crate::columns::Kept<$tables>, new: &'n mut $owned) -> $view<'n>
            where
                'g: 'n,
            {
                #[allow(unused_imports, reason = "not every set of tables needs all of these")]
                use {$crate::columns::{Holds::*, columns}, $tables::*};
                $view { $($(
                    $name: columns!(@column $tables::$table, $name: $ty $(=> $holds)?).keep(self.$name, &mut new.$name, kept),
                )*)* }
            }

            pub(crate) fn bytes(&self) -> [&'g [u8]; { $tables::COLUMNS }] {
                [$($($crate::columns::bytes(self.$name),)*)*]
            }

            /// The number of elements in each column.
            pub(crate) fn lengths(&self) -> [u32; { $tables::COLUMNS }] {
                [$($(u32::try_from(self.$name.len()).expect("a column has fewer than 2^32 rows"),)*)*]
            }

            /// How many rows each table has, or what is wrong with them.
            pub(crate) fn rows(&self) -> Result<[usize; { $tables::COUNT }], String> {
                use $crate::columns::{bytes, columns};
                #[allow(unused_imports, reason = "not every set of tables needs all of these")]
                use {$crate::columns::Holds::*, $tables::*};
                // The first column of a table says how many rows it has. All others have to agree.
                let rows = [$(
                    [$(columns!(@column $tables::$table, $name: $ty $(=> $holds)?).rows(self.$name.len()),)*][0],
                )*];
                let mut divided = [0; $tables::COUNT];
                let fits = $($(
                    columns!(@column $tables::$table, $name: $ty $(=> $holds)?)
                        .fits(bytes(self.$name), &rows, &mut divided) &&
                )*)* $($(
                    columns!(@column $tables::$table, $name: $ty $(=> $holds)?).covers(&rows, &divided) &&
                )*)* true;
                if fits { Ok(rows) } else { Err($crate::columns::wrong(&Self::COLUMNS, &self.bytes(), &rows)) }
            }

            pub(crate) fn from_bytes(columns: &[&'g [u8]]) -> Option<Self> {
                let mut columns = columns.iter();
                let view = $view { $($($name: $crate::columns::column(columns.next()?)?,)*)* };
                columns.next().is_none().then_some(view)
            }

            /// The rows from one set of positions to another.
            pub(crate) fn slice(&self, from: &[u32], to: &[u32]) -> Self {
                let mut at = 0;
                $view { $($($name: {
                    at += 1;
                    &self.$name[from[at - 1] as usize..to[at - 1] as usize]
                },)*)* }
            }
        }
    };
    (@column $table:expr, $name:ident: $ty:ty) => {
        $crate::columns::columns!(@column $table, $name: $ty => <$ty as $crate::columns::Cell<_>>::HOLDS)
    };
    (@column $table:expr, $name:ident: $ty:ty => $holds:expr) => {
        const { $crate::columns::Column { name: stringify!($name), size: size_of::<$ty>(), table: $table, holds: $holds } }
    };
}
pub(crate) use columns;
