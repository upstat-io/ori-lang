//! Matrices of any size and over any kind of number. The operators are made by macros, for values and for references.

use std::fmt;
use std::iter::{Copied, Flatten, Sum};
use std::ops::{Add, AddAssign, Mul, Neg, Sub};
use std::slice::Iter;

trait Number: Copy + Default + PartialEq + PartialOrd + fmt::Display + AddAssign + Sum
where
    Self: Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self>,
{
    const ONE: Self;

    fn is_zero(self) -> bool {
        self == Self::default()
    }
}

macro_rules! numbers {
    ($($ty:ty: $one:expr),+ $(,)?) => {
        $(
            impl Number for $ty {
                const ONE: Self = $one;
            }
        )+
    };
}

numbers! {
    i16: 1,
    i32: 1,
    i64: 1,
    u32: 1,
    u64: 1,
    f32: 1.0,
    f64: 1.0,
    Remainder<97>: Remainder(1),
    Remainder<1_000_003>: Remainder(1),
}

/// A number of which only the remainder counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Remainder<const BY: u64>(u64);

impl<const BY: u64> From<u64> for Remainder<BY> {
    fn from(number: u64) -> Self {
        Remainder(number % BY)
    }
}

impl<const BY: u64> fmt::Display for Remainder<BY> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl<const BY: u64> Sum for Remainder<BY> {
    fn sum<I: Iterator<Item = Self>>(all: I) -> Self {
        all.fold(Self::default(), Add::add)
    }
}

impl<const BY: u64> AddAssign for Remainder<BY> {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

macro_rules! remainder_operators {
    ($($trait:ident :: $method:ident = |$one:ident, $other:ident| $result:expr;)+) => {
        $(
            impl<const BY: u64> $trait for Remainder<BY> {
                type Output = Self;

                fn $method(self, Remainder($other): Self) -> Self {
                    let Remainder($one) = self;
                    Remainder(($result) % BY)
                }
            }
        )+
    };
}

remainder_operators! {
    Add::add = |one, other| one + other;
    Sub::sub = |one, other| one + BY - other;
    Mul::mul = |one, other| one * other;
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Matrix<T, const ROWS: usize, const COLUMNS: usize>([[T; COLUMNS]; ROWS]);

impl<T: Number, const ROWS: usize, const COLUMNS: usize> Default for Matrix<T, ROWS, COLUMNS> {
    fn default() -> Self {
        Matrix([[T::default(); COLUMNS]; ROWS])
    }
}

impl<T: Number, const ROWS: usize, const COLUMNS: usize> Matrix<T, ROWS, COLUMNS> {
    fn from_fn(mut of: impl FnMut(usize, usize) -> T) -> Self {
        Matrix(std::array::from_fn(|row| std::array::from_fn(|column| of(row, column))))
    }

    fn turned(&self) -> Matrix<T, COLUMNS, ROWS> {
        Matrix::from_fn(|row, column| self.0[column][row])
    }

    fn all(&self) -> Copied<Flatten<Iter<'_, [T; COLUMNS]>>> {
        self.0.iter().flatten().copied()
    }
}

impl<T: Number, const SIZE: usize> Matrix<T, SIZE, SIZE> {
    fn one() -> Self {
        Self::from_fn(|row, column| if row == column { T::ONE } else { T::default() })
    }

    fn power(self, mut times: u32) -> Self {
        let (mut result, mut square) = (Self::one(), self);
        loop {
            if times % 2 == 1 {
                result = &result * &square;
            }
            times /= 2;
            if times == 0 {
                return result;
            }
            square = &square * &square;
        }
    }

    fn trace(&self) -> T {
        (0..SIZE).map(|at| self.0[at][at]).sum()
    }
}

impl<'a, T, const ROWS: usize, const SHARED: usize, const COLUMNS: usize> Mul<&'a Matrix<T, SHARED, COLUMNS>>
    for &'a Matrix<T, ROWS, SHARED>
where
    T: Number,
{
    type Output = Matrix<T, ROWS, COLUMNS>;

    fn mul(self, other: &Matrix<T, SHARED, COLUMNS>) -> Self::Output {
        Matrix::from_fn(|row, column| self.0[row].iter().zip(&other.0).map(|(one, line)| *one * line[column]).sum())
    }
}

macro_rules! by_element {
    ($($trait:ident $method:ident $operator:tt),+) => {
        $(
            impl<T: Number, const ROWS: usize, const COLUMNS: usize> $trait for Matrix<T, ROWS, COLUMNS> {
                type Output = Self;

                fn $method(self, other: Self) -> Self {
                    &self $operator &other
                }
            }

            impl<T: Number, const ROWS: usize, const COLUMNS: usize> $trait for &Matrix<T, ROWS, COLUMNS> {
                type Output = Matrix<T, ROWS, COLUMNS>;

                fn $method(self, other: Self) -> Self::Output {
                    Matrix::from_fn(|row, column| self.0[row][column] $operator other.0[row][column])
                }
            }
        )+
    };
}

by_element!(Add add +, Sub sub -);

impl<T: Number + Neg<Output = T>, const ROWS: usize, const COLUMNS: usize> Neg for Matrix<T, ROWS, COLUMNS> {
    type Output = Self;

    fn neg(self) -> Self {
        Matrix(self.0.map(|row| row.map(T::neg)))
    }
}

impl<T: Number, const ROWS: usize, const COLUMNS: usize> fmt::Display for Matrix<T, ROWS, COLUMNS> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let width = self.all().map(|number| number.to_string().len()).max().unwrap_or(0);
        for row in &self.0 {
            let numbers: Vec<String> = row.iter().map(|number| format!("{number:>width$}")).collect();
            writeln!(f, "[{}]", numbers.join(" "))?;
        }
        Ok(())
    }
}

fn fibonacci<T: Number>(at: u32) -> T {
    let (zero, one) = (T::default(), T::ONE);
    let Matrix([[_, number], _]) = Matrix([[one, one], [one, zero]]).power(at);
    number
}

pub fn main() {
    println!(
        "{} {} {}",
        fibonacci::<u64>(60),
        fibonacci::<Remainder<97>>(60),
        fibonacci::<Remainder<1_000_003>>(1_000_000)
    );
    println!("{:.1} {}", fibonacci::<f64>(60), fibonacci::<i16>(20));

    let numbers = Matrix::<i32, 3, 4>::from_fn(|row, column| (row * 4 + column) as i32 - 5);
    let square = &numbers * &numbers.turned();
    print!("{numbers}{}{square}", numbers.turned());
    let zeros = numbers.all().filter(|number| number.is_zero()).count();
    println!("trace {}, {} zeros, largest {:?}", square.trace(), zeros, square.all().max());

    let difference = square - square.turned();
    assert_eq!(difference, Matrix::default());
    print!("{}", -(square + Matrix::one()));
    let halves = Matrix([[0.5, 0.25], [0.125, 1.5]]);
    print!("{}", halves.power(3) - &halves * &halves);
}
