use std::fs::{self, File, Metadata, Permissions};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::Path;
use std::time::SystemTime;

const PERMISSION_BITS: u32 = 0o777;
const OWNER_ONLY: u32 = 0o700;

pub fn mode_of(metadata: &Metadata) -> u32 {
    metadata.mode() & PERMISSION_BITS
}

pub fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
    fs::set_permissions(path, Permissions::from_mode(mode))
}

pub fn hide_from_others(directory: &Path) -> io::Result<()> {
    set_mode(directory, OWNER_ONLY)
}

pub fn copy_as_new(source: &Path, destination: &Path) -> io::Result<()> {
    fs::copy(source, destination)?;
    // On macOS a copy keeps the date of the original, unlike a file written by a command.
    File::open(destination)?.set_modified(SystemTime::now())
}

pub fn read_link(path: &Path) -> io::Result<String> {
    let target = fs::read_link(path)?.into_os_string().into_string();
    target.map_err(|_| io::Error::new(ErrorKind::InvalidData, "link is not UTF-8"))
}

pub fn create_link(target: &str, path: &Path) -> io::Result<()> {
    symlink(target, path)
}
