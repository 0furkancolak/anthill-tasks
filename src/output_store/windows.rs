use std::fs::{self, File, Metadata};
use std::io::{self, ErrorKind};
use std::path::Path;

/// Windows only knows whether a file is read-only.
const WRITABLE: u32 = 0o666;
const READ_ONLY: u32 = 0o444;

pub fn mode_of(metadata: &Metadata) -> u32 {
    match metadata.permissions().readonly() {
        true => READ_ONLY,
        false => WRITABLE,
    }
}

pub fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
    let mut permissions = fs::metadata(path)?.permissions();
    permissions.set_readonly(mode == READ_ONLY);
    fs::set_permissions(path, permissions)
}

/// `fs::copy` would also copy the date and the read-only mark, which protects the copy from us.
pub fn copy_as_new(source: &Path, destination: &Path) -> io::Result<()> {
    io::copy(&mut File::open(source)?, &mut File::create(destination)?).map(drop)
}

/// Creating a link needs administrator rights on most computers, so none is stored.
pub fn read_link(_path: &Path) -> io::Result<String> {
    Err(links_unsupported())
}

pub fn create_link(_target: &str, _path: &Path) -> io::Result<()> {
    Err(links_unsupported())
}

fn links_unsupported() -> io::Error {
    io::Error::new(ErrorKind::Unsupported, "links are not cached on Windows")
}
