//! Hashes files and remembers the results, so that unchanged files need not be read again.
//!
//! A remembered hash is used only if size, times and inode are the same. That is not enough for a
//! file that was changed twice within the resolution of its timestamps, so files changed shortly
//! before they were hashed are not remembered at all.

use std::collections::HashMap;
use std::fs::{self, Metadata};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::Error;
use crate::files::{self, Digest};
use crate::state::STATE_DIR;

#[cfg(test)]
mod tests;

const CACHE_FILE: &str = "hashes";
const TEMPORARY_FILE: &str = "hashes.new";
const HEADER: &str = "anthill-tasks hashes 1";
const DIGEST_CHARS: usize = 64;
/// Longer than the coarsest timestamps in use, which are the 2 seconds of FAT.
const SETTLING_NANOS: i128 = 3_000_000_000;
const NANOS_PER_SECOND: i128 = 1_000_000_000;

pub struct Hasher {
    root: PathBuf,
    /// `None` when caching is turned off.
    cache: Option<Mutex<Cache>>,
}

#[derive(Default)]
struct Cache {
    entries: HashMap<String, Entry>,
    has_new_entries: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    identity: Identity,
    digest: Digest,
}

/// What tells two versions of a file apart without reading it.
///
/// The change time matters because, unlike the modification time, programs cannot set it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Identity {
    size: u64,
    modified_nanos: i128,
    changed_nanos: i128,
    device: u64,
    inode: u64,
}

impl Hasher {
    pub fn without_cache(root: &Path) -> Self {
        Self { root: root.to_owned(), cache: None }
    }

    /// An unreadable cache only costs time, so it is treated as empty.
    pub fn with_cache(root: &Path) -> Self {
        let text = fs::read_to_string(root.join(STATE_DIR).join(CACHE_FILE)).unwrap_or_default();
        let cache = Cache { entries: parse(&text).unwrap_or_default(), has_new_entries: false };
        Self { root: root.to_owned(), cache: Some(Mutex::new(cache)) }
    }

    pub fn hash_file(&self, relative: &str) -> Result<Digest, Error> {
        let path = self.root.join(relative);
        self.hash_path(relative, &path).map_err(|cause| Error::io("hash", &path, &cause))
    }

    /// Hashes the names and contents of all outputs of a task. They must exist.
    pub fn hash_outputs(&self, outputs: &[String]) -> Result<Digest, Error> {
        let mut fields = Vec::new();
        for output in outputs {
            for file in files::files_under(&self.root, output)? {
                fields.push(self.hash_file(&file)?);
                fields.push(file);
            }
        }
        Ok(files::hash_fields(fields))
    }

    fn hash_path(&self, relative: &str, path: &Path) -> io::Result<Digest> {
        let metadata = fs::metadata(path).ok().filter(Metadata::is_file);
        let (Some(metadata), Some(cache)) = (metadata, &self.cache) else {
            return files::hash_path(path);
        };
        // Read before the contents: a change made while hashing then does not match the entry.
        let identity = Identity::of(&metadata);
        let started_at = now_nanos();
        if let Some(digest) = lock(cache).find(relative, identity) {
            return Ok(digest);
        }
        let digest = files::hash_path(path)?;
        if identity.is_settled(started_at) {
            lock(cache).insert(relative, Entry { identity, digest: digest.clone() });
        }
        Ok(digest)
    }

    /// Must only be called while holding the state lock.
    pub fn save(&self) -> Result<(), Error> {
        let Some(cache) = &self.cache else { return Ok(()) };
        let mut cache = lock(cache);
        if !cache.has_new_entries {
            return Ok(());
        }
        cache.entries.retain(|relative, _| self.root.join(relative).exists());
        let directory = self.root.join(STATE_DIR);
        let path = directory.join(CACHE_FILE);
        let temporary = directory.join(TEMPORARY_FILE);
        fs::File::create(&temporary)
            .and_then(|mut file| file.write_all(cache.to_text().as_bytes()))
            .and_then(|()| fs::rename(&temporary, &path))
            .map_err(|cause| Error::io("write", &path, &cause))
    }
}

fn lock(cache: &Mutex<Cache>) -> MutexGuard<'_, Cache> {
    cache.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Cache {
    fn find(&self, relative: &str, identity: Identity) -> Option<Digest> {
        self.entries
            .get(relative)
            .filter(|entry| entry.identity == identity)
            .map(|entry| entry.digest.clone())
    }

    fn insert(&mut self, relative: &str, entry: Entry) {
        // The file has one line per entry.
        if !relative.contains('\n') {
            self.entries.insert(relative.to_owned(), entry);
            self.has_new_entries = true;
        }
    }

    fn to_text(&self) -> String {
        let mut lines = vec![HEADER.to_owned()];
        lines.extend(self.entries.iter().map(|(relative, entry)| entry.to_line(relative)));
        lines.join("\n") + "\n"
    }
}

impl Entry {
    fn to_line(&self, relative: &str) -> String {
        let Identity { size, modified_nanos, changed_nanos, device, inode } = self.identity;
        format!("{} {size} {modified_nanos} {changed_nanos} {device} {inode} {relative}", self.digest)
    }
}

impl Identity {
    pub fn of(metadata: &Metadata) -> Self {
        let nanos = |seconds: i64, rest: i64| i128::from(seconds) * NANOS_PER_SECOND + i128::from(rest);
        Self {
            size: metadata.len(),
            modified_nanos: nanos(metadata.mtime(), metadata.mtime_nsec()),
            changed_nanos: nanos(metadata.ctime(), metadata.ctime_nsec()),
            device: metadata.dev(),
            inode: metadata.ino(),
        }
    }

    /// False also for times in the future, which would otherwise look settled forever.
    fn is_settled(&self, now_nanos: i128) -> bool {
        now_nanos - self.modified_nanos.max(self.changed_nanos) > SETTLING_NANOS
    }
}

fn now_nanos() -> i128 {
    let since_epoch = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    i128::try_from(since_epoch.as_nanos()).unwrap_or(0)
}

/// Returns nothing if any line is damaged.
fn parse(text: &str) -> io::Result<HashMap<String, Entry>> {
    let mut lines = text.strip_suffix('\n').unwrap_or(text).split('\n');
    if lines.next() != Some(HEADER) {
        return Err(ErrorKind::InvalidData.into());
    }
    lines.map(|line| parse_line(line).ok_or_else(|| ErrorKind::InvalidData.into())).collect()
}

fn parse_line(line: &str) -> Option<(String, Entry)> {
    let mut fields = line.splitn(7, ' ');
    let digest = fields.next().filter(|digest| digest.len() == DIGEST_CHARS)?.to_owned();
    let identity = Identity {
        size: fields.next()?.parse().ok()?,
        modified_nanos: fields.next()?.parse().ok()?,
        changed_nanos: fields.next()?.parse().ok()?,
        device: fields.next()?.parse().ok()?,
        inode: fields.next()?.parse().ok()?,
    };
    Some((fields.next()?.to_owned(), Entry { identity, digest }))
}
