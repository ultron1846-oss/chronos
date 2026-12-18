// Parser error types

use pest::error::Error as PestError;
use pest::RuleType;
use std::fmt;
use thiserror::Error;

/// Parser error with context
#[derive(Debug, Error)]
pub enum ParseError {
    #[error("LaTeX parse error: {0}")]
    Latex(#[from] pest::error::Error<crate::latex::Rule>),

    #[error("ASCII math parse error: {0}")]
    Ascii(#[from] pest::error::Error<crate::ascii::Rule>),

    #[error("Invalid number: {0}")]
    InvalidNumber(String),

    #[error("Unknown symbol: {0}")]
    UnknownSymbol(String),

    #[error("Unexpected end of input")]
    UnexpectedEof,

    #[error("Expected {expected}, found {found}")]
    UnexpectedToken { expected: String, found: String },

    #[error("Invalid expression: {0}")]
    InvalidExpression(String),
}

/// ASCII math grammar rule type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd)]
pub enum AsciiRule {
    Expression,
    Term,
    Factor,
    Power,
    Atom,
    Number,
    Integer,
    Float,
    Variable,
    Function,
    Group,
    AddSub,
    MulDiv,
    PowerOp,
    FunctionName,
    Derivative,
    Integral,
    Limit,
    Matrix,
    Piecewise,
    EOI,
}

/// Result type for parsing
pub type ParseResult<T> = Result<T, ParseError>;

/// Trait for parser implementations
pub trait Parser {
    type Rule: RuleType;

    fn parse(&self, input: &str) -> ParseResult<Vec<Self::Rule>>;
    fn parse_expression(&self, input: &str) -> ParseResult<Self::Rule>;
}

/// Span information for error reporting
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub fn len(&self) -> usize {
        self.end - self.start
    }
}

impl From<pest::Span<'_>> for Span {
    fn from(span: pest::Span<'_>) -> Self {
        Self::new(span.start(), span.end())
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}..{}]", self.start, self.end)
    }
}