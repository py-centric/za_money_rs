use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Error type for all financial calculations in `za-money-core`.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum MoneyError {
    /// Integer arithmetic overflow or underflow.
    #[error("arithmetic overflow")]
    Overflow,

    /// Attempted division by zero.
    #[error("division by zero")]
    DivisionByZero,

    /// Invalid interest, tax, or basis-point rate.
    #[error("invalid rate: {0}")]
    InvalidRate(String),

    /// Invalid input parameter.
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// Failed to parse a formatted ZAR amount.
    #[error("invalid ZAR format: {0}")]
    ParseError(String),
}
