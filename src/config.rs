use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

use crate::error::Error;
use crate::{files, graph, project_path};

#[cfg(test)]
mod tests;

const MAX_FILE_BYTES: u64 = 1024 * 1024;
const MAX_TASKS: usize = 1000;
const MAX_NAME_BYTES: usize = 100;
const MAX_TIMEOUT_SECS: u64 = 7 * 24 * 60 * 60;

pub type Tasks = BTreeMap<String, Task>;

pub struct Project {
    /// Directory of the tasks file. Commands run here and every path is relative to it.
    pub root: PathBuf,
    pub tasks: Tasks,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Task {
    pub description: String,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    #[serde(rename = "deps")]
    pub dependencies: Vec<String>,
    pub commands: Vec<String>,
    /// Names of environment variables whose values matter to the task.
    #[serde(rename = "env")]
    pub environment: Vec<String>,
    /// Run every time, even when nothing changed.
    pub always: bool,
    pub timeout_secs: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TasksFile {
    tasks: Tasks,
}

impl Task {
    pub fn timeout(&self) -> Option<Duration> {
        self.timeout_secs.map(Duration::from_secs)
    }
}

impl Project {
    pub fn load(file: &Path) -> Result<Self, Error> {
        let text = read_limited(file)?;
        let tasks = parse(&text).map_err(|error| Error::new(format!("{}: {error}", file.display())))?;
        let file = fs::canonicalize(file).map_err(|cause| Error::io("resolve", file, &cause))?;
        let root = file.parent().unwrap_or(Path::new("/")).to_owned();
        Ok(Self { root, tasks })
    }
}

fn read_limited(path: &Path) -> Result<String, Error> {
    let mut text = String::new();
    File::open(path)
        .and_then(|file| file.take(MAX_FILE_BYTES + 1).read_to_string(&mut text))
        .map_err(|cause| Error::io("read", path, &cause))?;
    if text.len() as u64 > MAX_FILE_BYTES {
        return Err(Error::new(format!("{} is larger than {MAX_FILE_BYTES} bytes", path.display())));
    }
    Ok(text)
}

fn parse(text: &str) -> Result<Tasks, Error> {
    let mut tasks = toml::from_str::<TasksFile>(text).map_err(|cause| Error::new(cause.to_string()))?.tasks;
    if tasks.is_empty() || tasks.len() > MAX_TASKS {
        return Err(Error::new(format!("expected 1 to {MAX_TASKS} tasks, found {}", tasks.len())));
    }
    for (name, task) in &mut tasks {
        validate_name(name)?;
        validate_task(task).map_err(|error| error.in_task(name))?;
    }
    reject_shared_outputs(&tasks)?;
    graph::validate(&tasks)?;
    Ok(tasks)
}

fn validate_name(name: &str) -> Result<(), Error> {
    let is_allowed = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.:/".contains(&byte);
    let starts_well = name.starts_with(|first: char| first.is_ascii_alphanumeric());
    if starts_well && name.len() <= MAX_NAME_BYTES && name.bytes().all(is_allowed) {
        return Ok(());
    }
    Err(Error::new(format!(
        "task name {name:?} must start with a letter or digit, use only letters, digits and -_.:/ \
         and have at most {MAX_NAME_BYTES} characters"
    )))
}

fn validate_task(task: &mut Task) -> Result<(), Error> {
    if task.commands.is_empty() && task.dependencies.is_empty() {
        return Err(Error::new("needs at least one entry in 'commands' or 'deps'"));
    }
    if task.description.contains(char::is_control) {
        return Err(Error::new("description must be a single line without control characters"));
    }
    if task.timeout_secs.is_some_and(|seconds| !(1..=MAX_TIMEOUT_SECS).contains(&seconds)) {
        return Err(Error::new(format!("timeout_secs must be from 1 to {MAX_TIMEOUT_SECS}")));
    }
    task.environment.iter().try_for_each(|name| validate_variable(name))?;
    for path in task.inputs.iter_mut().chain(&mut task.outputs) {
        *path = project_path::normalize(path)?;
    }
    task.inputs.iter().try_for_each(|pattern| files::validate_pattern(pattern))
}

/// Does not repeat the value of `NAME=value` in the message because it may be secret.
fn validate_variable(entry: &str) -> Result<(), Error> {
    match entry.split_once('=') {
        Some((name, _)) => Err(Error::new(format!("env entry '{name}' must be written without a value"))),
        None if entry.is_empty() || entry.contains('\0') => Err(Error::new("env contains an invalid name")),
        None => Ok(()),
    }
}

/// Two tasks writing the same path would overwrite each other in an unpredictable order.
fn reject_shared_outputs(tasks: &Tasks) -> Result<(), Error> {
    let mut owners: Vec<(&str, &str)> = Vec::new();
    for (name, task) in tasks {
        for output in &task.outputs {
            let clash =
                owners.iter().find(|(owner, path)| owner != name && project_path::overlaps(path, output));
            if let Some((owner, path)) = clash {
                return Err(Error::new(format!(
                    "tasks '{owner}' and '{name}' have overlapping outputs '{path}' and '{output}'"
                )));
            }
            owners.push((name, output));
        }
    }
    Ok(())
}
