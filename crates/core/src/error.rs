use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("session not found: {0}")]
    NotFound(String),
    #[error("unknown agent: {0}")]
    UnknownAgent(String),
    #[error("{0} sessions can't be written to")]
    ReadOnly(String),
    #[error("the session is already in {0}; pick a different agent")]
    SameAgent(String),
    #[error("invalid message range: {0}")]
    Range(String),
    #[error("{0}")]
    Txcript(#[from] txcript::Error),
    #[error("could not open a terminal: {0}")]
    Launch(String),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Internal(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Errors cross the IPC boundary as their display string.
impl Serialize for Error {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}
