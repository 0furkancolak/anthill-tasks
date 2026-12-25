//! Keeps copies of task outputs, so that returning to an earlier state of the inputs does not
//! need the commands. File contents are stored once under their hash; an entry per task state
//! lists which contents belong where.

use std::collections::{BTreeSet, HashSet};
use std::fs::{self, File, Permissions};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::config::{OutputCacheSettings, Task};
use crate::error::Error;
use crate::files::{self, Digest};
use crate::project_path;
use crate::snapshot::Snapshot;
use crate::state::STATE_DIR;

const STORE_DIR: &str = "outputs";
const OBJECTS_DIR: &str = "objects";
const ENTRIES_DIR: &str = "entries";
const TEMPORARY_FILE: &str = "temporary";
const KEY_VERSION: &str = "outputs 1";
const BYTES_PER_MB: u64 = 1024 * 1024;
const PERMISSION_BITS: u32 = 0o777;
const OWNER_ONLY: u32 = 0o700;

pub struct OutputStore {
    root: PathBuf,
    directory: PathBuf,
    max_bytes: u64,
    /// Only one thread at a time may copy or delete stored files.
    access: Mutex<()>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Entry {
    files: Vec<StoredFile>,
}

#[derive(Debug, Serialize, Deserialize)]
struct StoredFile {
    path: String,
    content: Content,
}

#[derive(Debug, Serialize, Deserialize)]
enum Content {
    File { digest: Digest, size: u64, mode: u32 },
    Link { target: String },
}

#[derive(Debug, PartialEq, Eq)]
pub enum Stored {
    Yes,
    TooLarge,
}

impl OutputStore {
    pub fn new(root: &Path, settings: OutputCacheSettings) -> Self {
        Self {
            root: root.to_owned(),
            directory: root.join(STATE_DIR).join(STORE_DIR),
            max_bytes: settings.max_mb.saturating_mul(BYTES_PER_MB),
            access: Mutex::new(()),
        }
    }

    /// Identifies everything that decides what the outputs look like.
    pub fn key(name: &str, task: &Task, snapshot: &Snapshot) -> Result<Digest, Error> {
        let snapshot = toml::to_string(snapshot)
            .map_err(|cause| Error::new(format!("cannot encode the state of '{name}': {cause}")))?;
        let mut fields = vec![KEY_VERSION, name, &snapshot];
        fields.extend(task.outputs.iter().map(String::as_str));
        Ok(files::hash_fields(fields))
    }

    /// Returns the entry only if restoring it leaves exactly the stored files behind. Nothing is
    /// ever deleted to make that true, because an unknown file may belong to the user.
    pub fn find(&self, key: &str, task: &Task) -> Option<Entry> {
        let _access = self.lock();
        let text = fs::read_to_string(self.entry_path(key)).ok()?;
        let entry: Entry = toml::from_str(&text).ok()?;
        let is_complete = entry.files.iter().all(|file| self.is_available(file));
        (is_complete && entry.belongs_to(task) && self.has_no_other_files(&entry, task)).then_some(entry)
    }

    fn is_available(&self, file: &StoredFile) -> bool {
        match &file.content {
            Content::File { digest, .. } => self.object_path(digest).is_file(),
            Content::Link { .. } => true,
        }
    }

    fn has_no_other_files(&self, entry: &Entry, task: &Task) -> bool {
        let stored: BTreeSet<&String> = entry.files.iter().map(|file| &file.path).collect();
        task.outputs.iter().all(|output| match files::existing_files_under(&self.root, output) {
            Ok(existing) => existing.iter().all(|path| stored.contains(path)),
            Err(_) => false,
        })
    }

    pub fn restore(&self, key: &str, entry: &Entry) -> io::Result<()> {
        let _access = self.lock();
        for file in &entry.files {
            self.restore_file(file)?;
        }
        // The entries that were not used for the longest time are dropped first.
        File::options().write(true).open(self.entry_path(key))?.set_modified(SystemTime::now())
    }

    fn restore_file(&self, file: &StoredFile) -> io::Result<()> {
        let temporary = self.fresh_temporary()?;
        match &file.content {
            Content::File { digest, mode, .. } => {
                self.copy_verified(&self.object_path(digest), &temporary, digest)?;
                // On macOS a copy keeps the date of the original, unlike a file written by a command.
                File::open(&temporary)?.set_modified(SystemTime::now())?;
                fs::set_permissions(&temporary, Permissions::from_mode(*mode))?;
            }
            Content::Link { target } => symlink(target, &temporary)?,
        }
        let destination = self.root.join(&file.path);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::rename(temporary, destination)
    }

    pub fn store(&self, key: &str, task: &Task) -> Result<Stored, Error> {
        let _access = self.lock();
        let entry = self.describe_outputs(task)?;
        if entry.size() > self.max_bytes {
            return Ok(Stored::TooLarge);
        }
        self.write_entry(key, &entry).map_err(|cause| Error::io("store", &self.directory, &cause))?;
        self.drop_oldest().map_err(|cause| Error::io("clean up", &self.directory, &cause))?;
        Ok(Stored::Yes)
    }

    fn describe_outputs(&self, task: &Task) -> Result<Entry, Error> {
        let mut stored = Vec::new();
        for output in &task.outputs {
            for path in files::files_under(&self.root, output)? {
                let full_path = self.root.join(&path);
                let content =
                    Content::of(&full_path).map_err(|cause| Error::io("read", &full_path, &cause))?;
                stored.push(StoredFile { path, content });
            }
        }
        Ok(Entry { files: stored })
    }

    fn write_entry(&self, key: &str, entry: &Entry) -> io::Result<()> {
        fs::create_dir_all(self.directory.join(OBJECTS_DIR))?;
        fs::create_dir_all(self.directory.join(ENTRIES_DIR))?;
        fs::set_permissions(&self.directory, Permissions::from_mode(OWNER_ONLY))?;
        for file in &entry.files {
            if let Content::File { digest, .. } = &file.content {
                self.store_object(&self.root.join(&file.path), digest)?;
            }
        }
        let text = toml::to_string(entry).map_err(io::Error::other)?;
        let temporary = self.fresh_temporary()?;
        fs::write(&temporary, text)?;
        fs::rename(temporary, self.entry_path(key))
    }

    /// An existing object is replaced, which repairs it if it was damaged.
    fn store_object(&self, source: &Path, digest: &Digest) -> io::Result<()> {
        let temporary = self.fresh_temporary()?;
        self.copy_verified(source, &temporary, digest)?;
        fs::rename(temporary, self.object_path(digest))
    }

    fn copy_verified(&self, source: &Path, destination: &Path, digest: &Digest) -> io::Result<()> {
        fs::copy(source, destination)?;
        match files::hash_path(destination)? == *digest {
            true => Ok(()),
            false => Err(io::Error::new(ErrorKind::InvalidData, "the contents do not match their hash")),
        }
    }

    fn drop_oldest(&self) -> io::Result<()> {
        let mut entries = Vec::new();
        for file in fs::read_dir(self.directory.join(ENTRIES_DIR))? {
            let path = file?.path();
            entries.push((fs::metadata(&path)?.modified()?, path));
        }
        entries.sort_by(|first, second| second.cmp(first));

        let mut kept_objects = HashSet::new();
        let mut kept_bytes = 0;
        for (_, path) in entries {
            let entry: Option<Entry> = toml::from_str(&fs::read_to_string(&path)?).ok();
            let new_objects: HashSet<(Digest, u64)> = entry
                .iter()
                .flat_map(Entry::objects)
                .filter(|object| !kept_objects.contains(object))
                .collect();
            let new_bytes: u64 = new_objects.iter().map(|(_, size)| size).sum();
            if entry.is_none() || kept_bytes + new_bytes > self.max_bytes {
                fs::remove_file(path)?;
                continue;
            }
            kept_bytes += new_bytes;
            kept_objects.extend(new_objects);
        }
        self.remove_objects_except(&kept_objects)
    }

    fn remove_objects_except(&self, kept: &HashSet<(Digest, u64)>) -> io::Result<()> {
        let kept: HashSet<&str> = kept.iter().map(|(digest, _)| digest.as_str()).collect();
        for object in fs::read_dir(self.directory.join(OBJECTS_DIR))? {
            let object = object?;
            if !object.file_name().to_str().is_some_and(|name| kept.contains(name)) {
                fs::remove_file(object.path())?;
            }
        }
        Ok(())
    }

    /// Removes what an interrupted run may have left and returns the now unused path.
    fn fresh_temporary(&self) -> io::Result<PathBuf> {
        let path = self.directory.join(TEMPORARY_FILE);
        match fs::remove_file(&path) {
            Err(cause) if cause.kind() != ErrorKind::NotFound => Err(cause),
            _ => Ok(path),
        }
    }

    fn object_path(&self, digest: &str) -> PathBuf {
        self.directory.join(OBJECTS_DIR).join(digest)
    }

    fn entry_path(&self, key: &str) -> PathBuf {
        self.directory.join(ENTRIES_DIR).join(key)
    }

    fn lock(&self) -> MutexGuard<'_, ()> {
        self.access.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Entry {
    /// Guards against a damaged entry: it may only write below the outputs, and must fill them all.
    fn belongs_to(&self, task: &Task) -> bool {
        let is_output = |file: &StoredFile| {
            project_path::normalize(&file.path).is_ok_and(|path| path == file.path)
                && task.outputs.iter().any(|output| project_path::is_within(&file.path, output))
        };
        let is_filled =
            |output: &String| self.files.iter().any(|file| project_path::is_within(&file.path, output));
        self.files.iter().all(is_output) && task.outputs.iter().all(is_filled)
    }

    fn size(&self) -> u64 {
        self.objects().collect::<HashSet<_>>().iter().map(|(_, size)| size).sum()
    }

    fn objects(&self) -> impl Iterator<Item = (Digest, u64)> {
        self.files.iter().filter_map(|file| match &file.content {
            Content::File { digest, size, .. } => Some((digest.clone(), *size)),
            Content::Link { .. } => None,
        })
    }
}

impl Content {
    fn of(path: &Path) -> io::Result<Self> {
        let metadata = fs::symlink_metadata(path)?;
        if metadata.is_symlink() {
            let target = fs::read_link(path)?.into_os_string().into_string();
            let target = target.map_err(|_| io::Error::new(ErrorKind::InvalidData, "link is not UTF-8"))?;
            return Ok(Self::Link { target });
        }
        let mode = metadata.mode() & PERMISSION_BITS;
        Ok(Self::File { digest: files::hash_path(path)?, size: metadata.len(), mode })
    }
}
