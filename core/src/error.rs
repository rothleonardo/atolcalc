#[derive(Debug, Clone, PartialEq)]
pub enum CalcError {
    Empty,
    /// The expression ended too soon; it may still be completed by typing.
    Incomplete,
    Syntax,
    UnknownName(String),
    ReservedName(String),
    DivisionByZero,
    Domain,
    TooLarge,
}
