//! `--init`: writes a first tasks file.

use std::fs::File;
use std::io::{ErrorKind, Write};
use std::path::Path;

use crate::error::Error;

#[cfg(unix)]
const SAMPLE: &str = include_str!("sample/tasks.toml");
#[cfg(windows)]
const SAMPLE: &str = include_str!("sample/tasks-windows.toml");

/// Never touches a file that exists.
pub fn create(path: &Path) -> Result<(), Error> {
    let mut file = File::create_new(path).map_err(|cause| match cause.kind() {
        ErrorKind::AlreadyExists => Error::new(format!("{} already exists", path.display())),
        _ => Error::io("create", path, &cause),
    })?;
    file.write_all(SAMPLE.as_bytes()).map_err(|cause| Error::io("write", path, &cause))
}
