//! Calculator engine: no user interface here, and input is never executed.

mod error;
mod eval;
mod format;
pub mod functions;
mod lexer;
mod parser;
pub mod programmer;
mod session;
pub mod units;

pub use error::CalcError;
pub use eval::{AngleUnit, Engine, Env, Number};
pub use format::{FormatOptions, Notation};
pub use lexer::{Token, tokenize};
pub use parser::{BinOp, Expr, Stmt, parse};
pub use session::Session;
