use std::fs::{File, Metadata, OpenOptions};
use std::io;
use std::mem;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;

use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_BASIC_INFO, FILE_FLAG_BACKUP_SEMANTICS, FILE_READ_ATTRIBUTES,
    FileBasicInfo, GetFileInformationByHandle, GetFileInformationByHandleEx,
};

use super::Identity;

/// Windows counts from the year 1601 in steps of 100 nanoseconds.
const STEPS_UNTIL_1970: i64 = 116_444_736_000_000_000;
const NANOS_PER_STEP: i128 = 100;

impl Identity {
    /// The standard library does not offer the change time and the number of a file.
    pub fn of(path: &Path, metadata: &Metadata) -> io::Result<Self> {
        // The flag is needed for a link to a directory.
        let file = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)?;
        let times = times_of(&file)?;
        let place = place_of(&file)?;
        Ok(Self {
            size: metadata.len(),
            modified_nanos: nanos_since_1970(times.LastWriteTime),
            changed_nanos: nanos_since_1970(times.ChangeTime),
            device: place.dwVolumeSerialNumber.into(),
            inode: u64::from(place.nFileIndexHigh) << u32::BITS | u64::from(place.nFileIndexLow),
        })
    }
}

fn times_of(file: &File) -> io::Result<FILE_BASIC_INFO> {
    let mut times = FILE_BASIC_INFO::default();
    let size = u32::try_from(mem::size_of_val(&times)).unwrap_or(u32::MAX);
    // SAFETY: the pointer and the size describe `times`, which has the type of this class.
    let result = unsafe {
        GetFileInformationByHandleEx(file.as_raw_handle(), FileBasicInfo, (&raw mut times).cast(), size)
    };
    match result {
        0 => Err(io::Error::last_os_error()),
        _ => Ok(times),
    }
}

fn place_of(file: &File) -> io::Result<BY_HANDLE_FILE_INFORMATION> {
    let mut place = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the file is open and `place` outlives the call.
    match unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut place) } {
        0 => Err(io::Error::last_os_error()),
        _ => Ok(place),
    }
}

fn nanos_since_1970(steps: i64) -> i128 {
    i128::from(steps - STEPS_UNTIL_1970) * NANOS_PER_STEP
}
