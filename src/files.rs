//! Finds and hashes the files of a task.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use glob::{MatchOptions, Pattern};
use sha2::{Digest as _, Sha256};

use crate::error::Error;
use crate::project_path;
use crate::state::STATE_DIR;

#[cfg(test)]
mod tests;

const READ_BUFFER_BYTES: usize = 64 * 1024;

/// Wildcards behave as in a shell: they stop at `/` and do not match hidden files.
const GLOB_OPTIONS: MatchOptions =
    MatchOptions { case_sensitive: true, require_literal_separator: true, require_literal_leading_dot: true };

/// The Finder of macOS writes this file into every directory that is opened in a window.
const FINDER_SETTINGS: &str = ".DS_Store";

/// A SHA-256 hash in hexadecimal.
pub type Digest = String;

pub fn validate_pattern(pattern: &str) -> Result<(), Error> {
    Pattern::new(pattern)
        .map(|_| ())
        .map_err(|cause| Error::new(format!("input pattern '{pattern}' is invalid: {cause}")))
}

/// Lists the files matched by an input pattern, relative to `root`.
///
/// `None` means that the pattern is a plain path and nothing exists there.
pub fn expand_input(root: &Path, pattern: &str) -> Result<Option<BTreeSet<String>>, Error> {
    // An existing path wins, so that a file really named `[id].txt` can be an input.
    if exists(root, pattern)? {
        return files_under(root, pattern).map(Some);
    }
    if !has_wildcard(pattern) {
        return Ok(None);
    }
    expand_glob(root, pattern).map(Some)
}

pub fn has_wildcard(text: &str) -> bool {
    text.contains(['*', '?', '['])
}

/// Whether an input pattern is certain to read from an output, judging by the paths alone.
///
/// A wildcard that matches the output itself does not count: directories are not inputs, and
/// whether the output is one is unknown until it exists.
pub fn reads_from(pattern: &str, output: &str) -> bool {
    if !has_wildcard(pattern) {
        return project_path::overlaps(pattern, output);
    }
    let fixed_parts: Vec<&str> = pattern.split('/').take_while(|part| !has_wildcard(part)).collect();
    project_path::is_within(&fixed_parts.join("/"), output)
}

fn expand_glob(root: &Path, pattern: &str) -> Result<BTreeSet<String>, Error> {
    let root_text = root.to_str().ok_or_else(|| not_utf8(root))?;
    // The glob crate matches only directories with a trailing `**`; users expect the files in them.
    let suffix = if pattern.ends_with("**") { "/*" } else { "" };
    let full_pattern = format!("{}/{pattern}{suffix}", Pattern::escape(root_text));
    let matches = glob::glob_with(&full_pattern, GLOB_OPTIONS)
        .map_err(|cause| Error::new(format!("input pattern '{pattern}' is invalid: {cause}")))?;
    let mut files = BTreeSet::new();
    for path in matches {
        let path = path.map_err(|cause| Error::io("search", cause.path(), cause.error()))?;
        if !path.is_dir() {
            files.insert(relative_text(root, &path)?);
        }
    }
    files.retain(|path| !project_path::is_within(path, STATE_DIR));
    Ok(files)
}

pub fn exists(root: &Path, relative: &str) -> Result<bool, Error> {
    let path = root.join(relative);
    match path.try_exists() {
        // Windows refuses to look for a name with a wildcard, because no file can have it.
        Err(cause) if cfg!(windows) && cause.kind() == io::ErrorKind::InvalidFilename => Ok(false),
        result => result.map_err(|cause| Error::io("access", &path, &cause)),
    }
}

/// Like `files_under`, but nothing is found where nothing exists.
pub fn existing_files_under(root: &Path, relative: &str) -> Result<BTreeSet<String>, Error> {
    match fs::symlink_metadata(root.join(relative)) {
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => Ok(BTreeSet::new()),
        _ => files_under(root, relative),
    }
}

/// The path itself if it is a file, or everything below it that is not a directory.
pub fn files_under(root: &Path, relative: &str) -> Result<BTreeSet<String>, Error> {
    let mut files = BTreeSet::new();
    let mut pending = vec![root.join(relative)];
    while let Some(path) = pending.pop() {
        let metadata = fs::symlink_metadata(&path).map_err(|cause| Error::io("access", &path, &cause))?;
        if metadata.is_dir() && path.ends_with(STATE_DIR) {
            // Records of a project in a subdirectory change with every run.
        } else if metadata.is_dir() {
            pending.extend(directory_entries(&path)?);
        } else {
            files.insert(relative_text(root, &path)?);
        }
    }
    Ok(files)
}

fn directory_entries(directory: &Path) -> Result<Vec<PathBuf>, Error> {
    let mut paths: Vec<PathBuf> = fs::read_dir(directory)
        .and_then(|entries| entries.map(|entry| entry.map(|entry| entry.path())).collect())
        .map_err(|cause| Error::io("list", directory, &cause))?;
    paths.retain(|path| !path.ends_with(FINDER_SETTINGS));
    Ok(paths)
}

fn relative_text(root: &Path, path: &Path) -> Result<String, Error> {
    let relative = path.strip_prefix(root).unwrap_or(path);
    let text = relative.to_str().ok_or_else(|| not_utf8(path))?;
    Ok(project_path::with_slashes(text))
}

fn not_utf8(path: &Path) -> Error {
    Error::new(format!("path {} is not valid UTF-8", path.display()))
}

pub fn hash_path(path: &Path) -> io::Result<Digest> {
    let is_symlink = fs::symlink_metadata(path)?.is_symlink();
    // Metadata of a dangling link cannot be read; the link text still identifies it.
    let is_regular_file = fs::metadata(path).is_ok_and(|target| target.is_file());
    if is_regular_file {
        return hash_contents(path);
    }
    if is_symlink {
        return Ok(hash_fields([b"symlink", fs::read_link(path)?.as_os_str().as_encoded_bytes()]));
    }
    // Opening a pipe or a device could block forever.
    Err(io::Error::new(io::ErrorKind::InvalidInput, "not a regular file"))
}

fn hash_contents(path: &Path) -> io::Result<Digest> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; READ_BUFFER_BYTES];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => return Ok(finish(hasher)),
            Ok(length) => hasher.update(&buffer[..length]),
            Err(cause) if cause.kind() == io::ErrorKind::Interrupted => {}
            Err(cause) => return Err(cause),
        }
    }
}

/// Hashes a list. Lengths are included so that `["ab"]` and `["a", "b"]` differ.
pub fn hash_fields(fields: impl IntoIterator<Item = impl AsRef<[u8]>>) -> Digest {
    let mut hasher = Sha256::new();
    for field in fields {
        let bytes = field.as_ref();
        hasher.update((bytes.len() as u64).to_le_bytes());
        hasher.update(bytes);
    }
    finish(hasher)
}

fn finish(hasher: Sha256) -> Digest {
    hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect()
}
