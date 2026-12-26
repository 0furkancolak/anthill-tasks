use std::fs::Metadata;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use super::Identity;

const NANOS_PER_SECOND: i128 = 1_000_000_000;

impl Identity {
    pub fn of(_path: &Path, metadata: &Metadata) -> io::Result<Self> {
        let nanos = |seconds: i64, rest: i64| i128::from(seconds) * NANOS_PER_SECOND + i128::from(rest);
        Ok(Self {
            size: metadata.len(),
            modified_nanos: nanos(metadata.mtime(), metadata.mtime_nsec()),
            changed_nanos: nanos(metadata.ctime(), metadata.ctime_nsec()),
            device: metadata.dev(),
            inode: metadata.ino(),
        })
    }
}
