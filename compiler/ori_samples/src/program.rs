//! What a program looks like, and how a random one is made.

pub const VARIABLES: usize = 4;

/// A program. Its result is what it returns, or what its first variable holds at the end.
#[derive(Debug)]
pub struct Program {
    /// How many variables are parameters. The others are declared without a value.
    pub parameters: usize,
    /// Whether each variable may be given a second value.
    pub mutable: [bool; VARIABLES],
    pub body: Vec<Stmt>,
}

#[derive(Debug)]
pub struct Stmt {
    /// Every statement of a program has a number of its own.
    pub id: u32,
    pub kind: Kind,
}

#[derive(Debug)]
pub enum Expr {
    Variable(usize),
    Constant(u8),
    Sum(usize, usize),
}

/// `variable < constant`
pub type Test = (usize, u8);

#[derive(Debug)]
pub enum Kind {
    Set(usize, Expr),
    /// Adds something to what the variable holds.
    Update(usize, Expr),
    /// Names a variable without a look at its value.
    Mention(usize),
    Log(usize),
    If(Test, Vec<Stmt>, Vec<Stmt>),
    Loop(Vec<Stmt>),
    Block(Vec<Stmt>),
    /// Leaves the loop or block that lies this many levels further out.
    Break(usize),
    /// Goes to the next round of the loop that lies this many levels further out.
    Continue(usize),
    Return(usize),
    /// Ends the whole program.
    Exit,
}

/// Numbers that look random and are the same in every run.
pub struct Random(u64);

impl Default for Random {
    fn default() -> Self {
        Random(0x9E37_79B9_7F4A_7C15)
    }
}

impl Random {
    pub fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }

    /// A program whose first variables are parameters.
    pub fn program(&mut self, parameters: usize) -> Program {
        let mutable = std::array::from_fn(|_| self.below(2) == 0);
        let mut make = Make { random: self, around: vec![], ids: 0 };
        Program { parameters, mutable, body: make.block(4) }
    }

    pub fn bytes(&mut self) -> [u8; VARIABLES] {
        std::array::from_fn(|_| self.below(256) as u8)
    }
}

struct Make<'r> {
    random: &'r mut Random,
    /// For each enclosing level, whether it is a loop.
    around: Vec<bool>,
    ids: u32,
}

impl Make<'_> {
    fn variable(&mut self) -> usize {
        self.random.below(VARIABLES as u64) as usize
    }

    fn expr(&mut self) -> Expr {
        match self.random.below(4) {
            0 => Expr::Constant(self.random.below(256) as u8),
            1 => Expr::Variable(self.variable()),
            _ => Expr::Sum(self.variable(), self.variable()),
        }
    }

    fn block(&mut self, depth: u32) -> Vec<Stmt> {
        (0..self.random.below(5)).map(|_| self.stmt(depth)).collect()
    }

    fn nested(&mut self, depth: u32, is_loop: bool) -> Vec<Stmt> {
        self.around.push(is_loop);
        let body = self.block(depth);
        self.around.pop();
        body
    }

    fn stmt(&mut self, depth: u32) -> Stmt {
        self.ids += 1;
        let id = self.ids;
        let nested = if depth == 0 { 0 } else { 6 };
        let kind = match self.random.below(12 + nested) {
            0..=2 => Kind::Set(self.variable(), self.expr()),
            3 => Kind::Update(self.variable(), self.expr()),
            4 if self.random.below(4) == 0 => Kind::Mention(self.variable()),
            7 | 8 if !self.around.is_empty() => Kind::Break(self.random.below(self.around.len() as u64) as usize),
            9 | 10 if self.around.contains(&true) => {
                let levels = self.around.len();
                let loops: Vec<usize> = (0..levels).filter(|n| self.around[levels - 1 - n]).collect();
                Kind::Continue(loops[self.random.below(loops.len() as u64) as usize])
            }
            11 if self.random.below(4) == 0 => Kind::Exit,
            11 => Kind::Return(self.variable()),
            12..=14 => {
                let test = (self.variable(), self.random.below(256) as u8);
                Kind::If(test, self.block(depth - 1), self.block(depth - 1))
            }
            15 | 16 => Kind::Loop(self.nested(depth - 1, true)),
            17 => Kind::Block(self.nested(depth - 1, false)),
            _ => Kind::Log(self.variable()),
        };
        Stmt { id, kind }
    }
}
