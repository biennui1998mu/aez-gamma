//! Errors carry a sentence for the player and, apart from it, the technical detail for the log.
use std::fmt;

#[derive(Debug, Clone, serde::Serialize)]
pub struct Error {
    pub message: String,
    pub detail: String,
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), detail: String::new() }
    }
    pub fn with(message: impl Into<String>, detail: impl fmt::Display) -> Self {
        Self { message: message.into(), detail: detail.to_string() }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.detail.is_empty() {
            f.write_str(&self.message)
        } else {
            write!(f, "{} ({})", self.message, self.detail)
        }
    }
}

impl std::error::Error for Error {}

/// Adds the sentence for the player to a lower-level failure.
pub trait Explain<T> {
    fn explain(self, message: impl Into<String>) -> Result<T>;
}

impl<T, E: fmt::Display> Explain<T> for std::result::Result<T, E> {
    fn explain(self, message: impl Into<String>) -> Result<T> {
        self.map_err(|e| Error::with(message, e))
    }
}
