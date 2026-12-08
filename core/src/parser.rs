//! Recursive descent parser.
//!
//! stmt    := (name "=")? expr
//! expr    := term (("+" | "-") term)*
//! term    := unary (("*" | "/" | "mod") unary | implicit)*
//! unary   := ("+" | "-" | "√") unary | power
//! power   := postfix ("^" unary)?
//! postfix := primary ("%" | "!")*
//! primary := number | name | name "(" expr (";" expr)* ")" | "(" expr ")"

use crate::{CalcError, Token, functions::is_function, tokenize};

const MAX_TOKENS: usize = 1000;
const MAX_DEPTH: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    /// `a + b%`: b percent of a, added to a.
    AddPct,
    /// `a - b%`: b percent of a, taken from a.
    SubPct,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Num(String),
    Name(String),
    Neg(Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Percent(Box<Expr>),
    Factorial(Box<Expr>),
    Call(String, Vec<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Expr(Expr),
    Assign(String, Expr),
}

pub fn parse(src: &str) -> Result<Stmt, CalcError> {
    let tokens = tokenize(src)?;
    if tokens.is_empty() {
        return Err(CalcError::Empty);
    }
    if tokens.len() > MAX_TOKENS {
        return Err(CalcError::TooLarge);
    }
    let assigned = match (&tokens[0], tokens.get(1)) {
        (Token::Name(name), Some(Token::Equals)) => Some(name.clone()),
        _ => None,
    };
    let mut parser = Parser {
        pos: if assigned.is_some() { 2 } else { 0 },
        tokens,
        depth: 0,
    };
    let expr = parser.expr()?;
    if parser.pos < parser.tokens.len() {
        return Err(CalcError::Syntax);
    }
    Ok(match assigned {
        Some(name) => Stmt::Assign(name, expr),
        None => Stmt::Expr(expr),
    })
}

/// The value of a term that is a signed percentage, without the "%".
fn percentage(term: &Expr) -> Option<Expr> {
    match term {
        Expr::Percent(value) => Some((**value).clone()),
        Expr::Neg(inner) => percentage(inner).map(|v| Expr::Neg(Box::new(v))),
        _ => None,
    }
}

fn binary(op: BinOp, lhs: Expr, rhs: Expr) -> Expr {
    Expr::Binary(op, Box::new(lhs), Box::new(rhs))
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn eat(&mut self, token: Token) -> bool {
        let found = self.peek() == Some(&token);
        if found {
            self.pos += 1;
        }
        found
    }

    fn error_here(&self) -> CalcError {
        if self.pos < self.tokens.len() {
            CalcError::Syntax
        } else {
            CalcError::Incomplete
        }
    }

    fn expect(&mut self, token: Token) -> Result<(), CalcError> {
        if self.eat(token) {
            Ok(())
        } else {
            Err(self.error_here())
        }
    }

    fn expr(&mut self) -> Result<Expr, CalcError> {
        let mut lhs = self.term()?;
        loop {
            let subtract = match self.peek() {
                Some(Token::Plus) => false,
                Some(Token::Minus) => true,
                _ => return Ok(lhs),
            };
            self.pos += 1;
            let rhs = self.term()?;
            // Parentheses isolate a percentage: the term must end in "%".
            let relative = (self.tokens[self.pos - 1] == Token::Percent)
                .then(|| percentage(&rhs))
                .flatten();
            lhs = match (relative, subtract) {
                (Some(p), false) => binary(BinOp::AddPct, lhs, p),
                (Some(p), true) => binary(BinOp::SubPct, lhs, p),
                (None, false) => binary(BinOp::Add, lhs, rhs),
                (None, true) => binary(BinOp::Sub, lhs, rhs),
            };
        }
    }

    fn term(&mut self) -> Result<Expr, CalcError> {
        let mut lhs = self.unary()?;
        loop {
            let op = match self.peek() {
                Some(Token::Star) => BinOp::Mul,
                Some(Token::Slash) => BinOp::Div,
                Some(Token::Name(n)) if n == "mod" => BinOp::Mod,
                // Implicit multiplication: the operand starts right here.
                Some(Token::LParen | Token::Name(_) | Token::Sqrt) => {
                    lhs = binary(BinOp::Mul, lhs, self.unary()?);
                    continue;
                }
                _ => return Ok(lhs),
            };
            self.pos += 1;
            lhs = binary(op, lhs, self.unary()?);
        }
    }

    /// Every recursion passes through here, so this bounds the stack.
    fn unary(&mut self) -> Result<Expr, CalcError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(CalcError::TooLarge);
        }
        let result = if self.eat(Token::Minus) {
            self.unary().map(|e| Expr::Neg(Box::new(e)))
        } else if self.eat(Token::Plus) {
            self.unary()
        } else if self.eat(Token::Sqrt) {
            self.unary().map(|e| Expr::Call("sqrt".into(), vec![e]))
        } else {
            self.power()
        };
        self.depth -= 1;
        result
    }

    fn power(&mut self) -> Result<Expr, CalcError> {
        let base = self.postfix()?;
        if self.eat(Token::Caret) {
            return Ok(binary(BinOp::Pow, base, self.unary()?));
        }
        Ok(base)
    }

    fn postfix(&mut self) -> Result<Expr, CalcError> {
        let mut value = self.primary()?;
        // Each suffix nests the tree one level, so it counts as depth too.
        let mut suffixes = 0;
        loop {
            if self.eat(Token::Percent) {
                value = Expr::Percent(Box::new(value));
            } else if self.eat(Token::Bang) {
                value = Expr::Factorial(Box::new(value));
            } else {
                return Ok(value);
            }
            suffixes += 1;
            if suffixes > MAX_DEPTH {
                return Err(CalcError::TooLarge);
            }
        }
    }

    fn primary(&mut self) -> Result<Expr, CalcError> {
        match self.peek().cloned() {
            Some(Token::Num(text)) => {
                self.pos += 1;
                Ok(Expr::Num(text))
            }
            Some(Token::LParen) => {
                self.pos += 1;
                let inner = self.expr()?;
                self.expect(Token::RParen)?;
                Ok(inner)
            }
            Some(Token::Name(name)) if name != "mod" => {
                self.pos += 1;
                if !is_function(&name) {
                    return Ok(Expr::Name(name));
                }
                self.expect(Token::LParen)?;
                let mut args = vec![self.expr()?];
                while self.eat(Token::Semi) {
                    args.push(self.expr()?);
                }
                self.expect(Token::RParen)?;
                Ok(Expr::Call(name.to_ascii_lowercase(), args))
            }
            _ => Err(self.error_here()),
        }
    }
}
