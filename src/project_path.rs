//! Paths written in the tasks file: relative to its directory and never outside it.

use std::path::{Component, Path};

use crate::error::Error;
use crate::state::STATE_DIR;

#[cfg(test)]
mod tests;

/// Returns the path without `.` parts and doubled slashes, so that paths can be compared as text.
pub fn normalize(path: &str) -> Result<String, Error> {
    let mut parts = Vec::new();
    for component in Path::new(path).components() {
        match component {
            Component::CurDir => {}
            Component::Normal(part) => parts.push(part.to_string_lossy()),
            _ => return Err(Error::new(format!("path '{path}' must stay inside the project directory"))),
        }
    }
    match parts.first() {
        None => Err(Error::new(format!("path '{path}' does not name a file or directory"))),
        Some(first) if first == STATE_DIR => {
            Err(Error::new(format!("path '{path}' is reserved for anthill-tasks")))
        }
        Some(_) => Ok(parts.join("/")),
    }
}

pub fn is_within(path: &str, directory: &str) -> bool {
    path.strip_prefix(directory).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

pub fn overlaps(first: &str, second: &str) -> bool {
    is_within(first, second) || is_within(second, first)
}
