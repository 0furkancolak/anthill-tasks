use std::fmt;
use std::io;
use std::path::Path;

/// A problem described in words the user can act on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(String);

impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }

    pub fn io(action: &str, path: &Path, cause: &io::Error) -> Self {
        Self(format!("cannot {action} {}: {cause}", path.display()))
    }

    pub fn in_task(self, task: &str) -> Self {
        Self(format!("task '{task}': {}", self.0))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
