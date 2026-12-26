//! Remembers the snapshot of the last successful run of every task.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::console;
use crate::error::Error;
use crate::files::Digest;
use crate::snapshot::Snapshot;

#[cfg(test)]
mod tests;

pub const STATE_DIR: &str = ".anthill-tasks";
const STATE_FILE: &str = "state.toml";
const TEMPORARY_FILE: &str = "state.toml.new";
const IGNORE_FILE: &str = ".gitignore";
const IGNORE_EVERYTHING: &str = "*\n";
const LOCK_FILE: &str = "lock";
/// A short secret in `env` could be guessed from its hash. On Windows the file has the permissions
/// of the project directory.
#[cfg(unix)]
const OWNER_ONLY: u32 = 0o600;
const FORMAT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Records {
    version: u32,
    tasks: BTreeMap<String, Record>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// Hash of the outputs right after the run. Absent in records of older versions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outputs: Option<Digest>,
    #[serde(flatten)]
    pub snapshot: Snapshot,
}

impl Default for Records {
    fn default() -> Self {
        Self { version: FORMAT_VERSION, tasks: BTreeMap::new() }
    }
}

pub struct State {
    directory: PathBuf,
    records: Records,
}

/// Held while tasks run, so that two runs cannot overwrite each other's records.
pub struct StateLock {
    _file: File,
}

impl StateLock {
    pub fn acquire(root: &Path) -> Result<Self, Error> {
        let directory = root.join(STATE_DIR);
        fs::create_dir_all(&directory).map_err(|cause| Error::io("create", &directory, &cause))?;
        hide_from_git(&directory)?;
        let path = directory.join(LOCK_FILE);
        let file = File::create(&path).map_err(|cause| Error::io("create", &path, &cause))?;
        match file.try_lock() {
            Ok(()) => Ok(Self { _file: file }),
            Err(TryLockError::WouldBlock) => {
                Err(Error::new(format!("another anthill-tasks is already running in {}", root.display())))
            }
            Err(TryLockError::Error(cause)) => Err(Error::io("lock", &path, &cause)),
        }
    }
}

/// Also keeps file watchers that respect `.gitignore` from reacting to every run.
fn hide_from_git(directory: &Path) -> Result<(), Error> {
    let path = directory.join(IGNORE_FILE);
    match File::create_new(&path).and_then(|mut file| file.write_all(IGNORE_EVERYTHING.as_bytes())) {
        Err(cause) if cause.kind() != ErrorKind::AlreadyExists => Err(Error::io("write", &path, &cause)),
        _ => Ok(()),
    }
}

impl State {
    pub fn load(root: &Path) -> Result<Self, Error> {
        let directory = root.join(STATE_DIR);
        let path = directory.join(STATE_FILE);
        let records = match fs::read(&path) {
            Ok(bytes) => parse_records(&bytes).unwrap_or_else(|| {
                console::warning(&format!("ignoring unreadable records in {}", path.display()));
                Records::default()
            }),
            Err(cause) if cause.kind() == ErrorKind::NotFound => Records::default(),
            Err(cause) => return Err(Error::io("read", &path, &cause)),
        };
        Ok(Self { directory, records })
    }

    pub fn get(&self, task: &str) -> Option<&Record> {
        self.records.tasks.get(task)
    }

    pub fn record(&mut self, task: &str, record: Record) -> Result<(), Error> {
        self.records.tasks.insert(task.to_owned(), record);
        self.save()
    }

    /// Must be called before a task starts. Otherwise a failed run could leave broken outputs
    /// behind that match the record of an older success once the inputs are reverted.
    pub fn forget(&mut self, task: &str) -> Result<(), Error> {
        match self.records.tasks.remove(task) {
            Some(_) => self.save(),
            None => Ok(()),
        }
    }

    fn save(&self) -> Result<(), Error> {
        let path = self.directory.join(STATE_FILE);
        let text = toml::to_string(&self.records)
            .map_err(|cause| Error::new(format!("cannot encode {}: {cause}", path.display())))?;
        self.replace_file(&path, &text).map_err(|cause| Error::io("write", &path, &cause))
    }

    /// Renaming is atomic, so a crash leaves either the old or the new records, never half of them.
    fn replace_file(&self, path: &Path, text: &str) -> io::Result<()> {
        let temporary = self.directory.join(TEMPORARY_FILE);
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, OWNER_ONLY);
        let mut file = options.open(&temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temporary, path)
    }
}

fn parse_records(bytes: &[u8]) -> Option<Records> {
    let records: Records = toml::from_slice(bytes).ok()?;
    (records.version == FORMAT_VERSION).then_some(records)
}
