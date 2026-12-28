//! A small language of formulas: it is split into words, parsed into a tree, made simpler, printed and worked out.

use std::collections::HashMap;
use std::fmt;
use std::iter::Peekable;
use std::str::Chars;

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Name(String),
    Operator(Operator),
    Open,
    Close,
    Comma,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
}

impl Operator {
    fn binds(self) -> u8 {
        match self {
            Operator::Add | Operator::Subtract => 1,
            Operator::Multiply | Operator::Divide => 2,
            Operator::Power => 3,
        }
    }

    fn apply(self, left: f64, right: f64) -> Result<f64, Problem> {
        Ok(match self {
            Operator::Add => left + right,
            Operator::Subtract => left - right,
            Operator::Multiply => left * right,
            Operator::Divide if right == 0.0 => return Err(Problem::DividedByZero),
            Operator::Divide => left / right,
            Operator::Power => left.powf(right),
        })
    }
}

impl fmt::Display for Operator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Operator::Add => "+",
            Operator::Subtract => "-",
            Operator::Multiply => "*",
            Operator::Divide => "/",
            Operator::Power => "^",
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Problem {
    Unexpected { at: usize, what: char },
    Ends,
    Unknown(String),
    DividedByZero,
    Arguments { name: String, wanted: usize, given: usize },
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::Unexpected { at, what } => write!(f, "`{what}` at {at} was not expected"),
            Problem::Ends => write!(f, "the formula ends too early"),
            Problem::Unknown(name) => write!(f, "nothing is called {name:?}"),
            Problem::DividedByZero => f.write_str("something is divided by zero"),
            Problem::Arguments { name, wanted, given } => {
                write!(f, "{name} takes {wanted} argument{} and not {given}", if *wanted == 1 { "" } else { "s" })
            }
        }
    }
}

impl std::error::Error for Problem {}

struct Words<'a> {
    rest: Peekable<Chars<'a>>,
    at: usize,
}

impl<'a> Words<'a> {
    fn new(text: &'a str) -> Self {
        Words { rest: text.chars().peekable(), at: 0 }
    }

    fn take_while(&mut self, mut is_part: impl FnMut(char) -> bool) -> String {
        let mut word = String::new();
        while let Some(&c) = self.rest.peek() {
            if !is_part(c) {
                break;
            }
            word.push(c);
            self.rest.next();
            self.at += 1;
        }
        word
    }
}

impl Iterator for Words<'_> {
    type Item = Result<Token, Problem>;

    fn next(&mut self) -> Option<Self::Item> {
        self.take_while(char::is_whitespace);
        let &c = self.rest.peek()?;
        if c.is_ascii_digit() {
            let word = self.take_while(|c| c.is_ascii_digit() || c == '.');
            return Some(word.parse().map(Token::Number).map_err(|_| Problem::Unexpected { at: self.at, what: c }));
        }
        if c.is_alphabetic() {
            return Some(Ok(Token::Name(self.take_while(|c| c.is_alphanumeric() || c == '_'))));
        }
        self.rest.next();
        self.at += 1;
        Some(Ok(match c {
            '+' => Token::Operator(Operator::Add),
            '-' => Token::Operator(Operator::Subtract),
            '*' => Token::Operator(Operator::Multiply),
            '/' => Token::Operator(Operator::Divide),
            '^' => Token::Operator(Operator::Power),
            '(' => Token::Open,
            ')' => Token::Close,
            ',' => Token::Comma,
            what => return Some(Err(Problem::Unexpected { at: self.at - 1, what })),
        }))
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Tree {
    Number(f64),
    Name(String),
    Binary { operator: Operator, left: Box<Tree>, right: Box<Tree> },
    Call { name: String, arguments: Vec<Tree> },
}

struct Parser<I: Iterator<Item = Result<Token, Problem>>> {
    tokens: Peekable<I>,
}

impl<I: Iterator<Item = Result<Token, Problem>>> Parser<I> {
    fn next(&mut self) -> Result<Token, Problem> {
        self.tokens.next().ok_or(Problem::Ends)?
    }

    fn formula(&mut self, least: u8) -> Result<Tree, Problem> {
        let mut left = self.operand()?;
        while let Some(Ok(Token::Operator(operator))) = self.tokens.peek() {
            let operator = *operator;
            if operator.binds() < least {
                break;
            }
            self.next()?;
            let right = self.formula(operator.binds() + u8::from(operator != Operator::Power))?;
            left = Tree::Binary { operator, left: Box::new(left), right: Box::new(right) };
        }
        Ok(left)
    }

    fn operand(&mut self) -> Result<Tree, Problem> {
        match self.next()? {
            Token::Number(number) => Ok(Tree::Number(number)),
            Token::Name(name) if matches!(self.tokens.peek(), Some(Ok(Token::Open))) => {
                self.next()?;
                let mut arguments = Vec::new();
                loop {
                    if let Some(Ok(Token::Close)) = self.tokens.peek() {
                        self.next()?;
                        break;
                    }
                    arguments.push(self.formula(1)?);
                    if let Some(Ok(Token::Comma)) = self.tokens.peek() {
                        self.next()?;
                    }
                }
                Ok(Tree::Call { name, arguments })
            }
            Token::Name(name) => Ok(Tree::Name(name)),
            Token::Open => {
                let inside = self.formula(1)?;
                match self.next()? {
                    Token::Close => Ok(inside),
                    _ => Err(Problem::Ends),
                }
            }
            Token::Operator(Operator::Subtract) => {
                let right = Box::new(self.formula(3)?);
                Ok(Tree::Binary { operator: Operator::Subtract, left: Box::new(Tree::Number(0.0)), right })
            }
            _ => Err(Problem::Ends),
        }
    }
}

impl std::str::FromStr for Tree {
    type Err = Problem;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Parser { tokens: Words::new(text).peekable() }.formula(1)
    }
}

impl Tree {
    fn simplified(self) -> Tree {
        let Tree::Binary { operator, left, right } = self else {
            return self;
        };
        match (operator, left.simplified(), right.simplified()) {
            (Operator::Add, Tree::Number(zero), other) | (Operator::Add, other, Tree::Number(zero)) if zero == 0.0 => {
                other
            }
            (Operator::Multiply, Tree::Number(one), other) | (Operator::Multiply, other, Tree::Number(one))
                if one == 1.0 =>
            {
                other
            }
            (operator, Tree::Number(a), Tree::Number(b)) if operator != Operator::Divide => {
                operator.apply(a, b).map_or(Tree::Number(f64::NAN), Tree::Number)
            }
            (operator, left, right) => Tree::Binary { operator, left: Box::new(left), right: Box::new(right) },
        }
    }

    fn names<'t>(&'t self, found: &mut Vec<&'t str>) {
        match self {
            Tree::Number(_) => {}
            Tree::Name(name) => found.push(name),
            Tree::Binary { left, right, .. } => [left, right].into_iter().for_each(|side| side.names(found)),
            Tree::Call { arguments, .. } => arguments.iter().for_each(|argument| argument.names(found)),
        }
    }
}

impl fmt::Display for Tree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Tree::Number(number) => write!(f, "{number:.2}"),
            Tree::Name(name) => write!(f, "{name}"),
            Tree::Binary { operator, left, right } => write!(f, "({left} {operator} {right})"),
            Tree::Call { name, arguments } => {
                write!(f, "{name}(")?;
                for (at, argument) in arguments.iter().enumerate() {
                    if at > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{argument}")?;
                }
                f.write_str(")")
            }
        }
    }
}

type Function = Box<dyn Fn(&[f64]) -> f64>;

#[derive(Default)]
struct Scope {
    values: HashMap<String, f64>,
    functions: HashMap<&'static str, (usize, Function)>,
}

impl Scope {
    fn with_function(mut self, name: &'static str, wanted: usize, of: impl Fn(&[f64]) -> f64 + 'static) -> Self {
        self.functions.insert(name, (wanted, Box::new(of)));
        self
    }

    fn value(&self, tree: &Tree) -> Result<f64, Problem> {
        match tree {
            Tree::Number(number) => Ok(*number),
            Tree::Name(name) => self.values.get(name).copied().ok_or_else(|| Problem::Unknown(name.clone())),
            Tree::Binary { operator, left, right } => operator.apply(self.value(left)?, self.value(right)?),
            Tree::Call { name, arguments } => {
                let (wanted, function) =
                    self.functions.get(name.as_str()).ok_or_else(|| Problem::Unknown(name.to_owned()))?;
                if arguments.len() != *wanted {
                    let (name, wanted, given) = (name.clone(), *wanted, arguments.len());
                    return Err(Problem::Arguments { name, wanted, given });
                }
                let arguments = arguments.iter().map(|argument| self.value(argument)).collect::<Result<Vec<_>, _>>()?;
                Ok(function(&arguments))
            }
        }
    }
}

pub fn main() {
    let mut scope = Scope::default()
        .with_function("max", 2, |of| of.iter().copied().fold(f64::MIN, f64::max))
        .with_function("root", 1, |of| of[0].sqrt())
        .with_function("sum", 3, |of| of.iter().sum());
    scope
        .values
        .extend([("x", 3.0), ("y", 4.0), ("pi", std::f64::consts::PI)].map(|(name, of)| (name.to_string(), of)));
    let formulas =
        ["root(x^2 + y^2)", "1 * x + 0", "max(x, y) / (x - 3)", "sum(1, 2, 3) * pi", "2 ^ 3 ^ 2", "z + 1", "sum(1)"];
    for formula in formulas {
        let result = formula.parse::<Tree>().and_then(|tree| {
            let mut names = Vec::new();
            tree.names(&mut names);
            names.sort_unstable();
            names.dedup();
            let simple = tree.clone().simplified();
            println!("{formula} is {simple} and uses {}", names.join(", "));
            scope.value(&simple)
        });
        match result {
            Ok(value) => println!("{formula} = {value:.3}"),
            Err(problem) => println!("{formula}: {problem}"),
        }
    }
}
