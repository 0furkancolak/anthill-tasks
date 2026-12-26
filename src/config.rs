use std::collections::BTreeMap;
use std::env;
use std::ffi::OsStr;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::slice;
use std::time::Duration;

use serde::Deserialize;

use crate::error::Error;
use crate::{files, graph, loading, project_path, suggestion};

#[cfg(test)]
mod tests;

const MAX_FILE_BYTES: u64 = 1024 * 1024;
const MAX_TASKS: usize = 1000;
const MAX_NAME_BYTES: usize = 100;
const MAX_RETRIES: u32 = 100;
const MAX_CACHE_MB: u64 = 1024 * 1024;
const PLATFORMS: [&str; 3] = ["linux", "macos", "windows"];
const MAX_TIMEOUT_SECS: u64 = 7 * 24 * 60 * 60;

pub type Tasks = BTreeMap<String, Task>;

pub struct Project {
    /// Directory of the tasks file. Every path is relative to it.
    pub root: PathBuf,
    pub tasks: Tasks,
    /// The tasks file and everything it includes, relative to `root`.
    pub files: Vec<String>,
    pub output_cache: Option<OutputCacheSettings>,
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
    /// Connect the commands to the terminal. No other task runs at the same time.
    pub interactive: bool,
    /// How often a failed task is tried again.
    pub retries: u32,
    /// Run again when somebody changed the outputs.
    pub verify_outputs: bool,
    /// `false` keeps the outputs out of the output cache.
    pub cache: Option<bool>,
    /// Platforms on which the task runs. Without it, everywhere.
    pub only: Option<Platforms>,
    /// Names of the variables that the commands use.
    pub vars: Vec<String>,
    /// Directory in which the commands run, relative to the project.
    #[serde(skip)]
    pub directory: String,
    /// Every variable of the file. Those that the task does not list have no value.
    #[serde(skip)]
    pub variables: BTreeMap<String, Option<String>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Platforms {
    One(String),
    Many(Vec<String>),
}

impl Platforms {
    pub fn names(&self) -> &[String] {
        match self {
            Self::One(name) => slice::from_ref(name),
            Self::Many(names) => names,
        }
    }
}

/// Turns on storing the outputs of tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutputCacheSettings {
    pub max_mb: u64,
}

/// The contents of one file, before it is combined with others.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct TasksFile {
    pub vars: BTreeMap<String, String>,
    pub include: BTreeMap<String, String>,
    pub output_cache: Option<OutputCacheSettings>,
    pub tasks: Tasks,
}

impl Task {
    pub fn timeout(&self) -> Option<Duration> {
        self.timeout_secs.map(Duration::from_secs)
    }

    /// Explains why the task does not concern this computer.
    pub fn exclusion(&self) -> Option<String> {
        let names = self.only.as_ref()?.names();
        let is_excluded = !names.iter().any(|name| name == env::consts::OS);
        is_excluded.then(|| format!("only for {}", names.join(", ")))
    }

    /// Tasks without outputs have nothing to store.
    pub fn is_cacheable(&self) -> bool {
        self.cache != Some(false) && !self.always && !self.outputs.is_empty()
    }

    /// `values` are the variables of the file that defines the task.
    pub fn resolve_variables(&mut self, values: &BTreeMap<String, String>) -> Result<(), Error> {
        if let Some(unknown) = self.vars.iter().find(|name| !values.contains_key(*name)) {
            let hint = suggestion::hint(unknown, values.keys());
            return Err(Error::new(format!("unknown variable '{unknown}'{hint}")));
        }
        let value_of = |(name, value): (&String, &String)| {
            (name.clone(), self.vars.contains(name).then(|| value.clone()))
        };
        self.variables = values.iter().map(value_of).collect();
        Ok(())
    }
}

impl Project {
    /// `settings` replace the values of variables.
    pub fn load(file: &Path, settings: &BTreeMap<String, String>) -> Result<Self, Error> {
        let file = project_path::absolute(file).map_err(|cause| Error::io("read", file, &cause))?;
        let root = file.parent().unwrap_or(Path::new("/")).to_owned();
        let name = file.file_name().and_then(OsStr::to_str);
        let name = name.ok_or_else(|| Error::new("the name of the tasks file is not valid UTF-8"))?;
        let loaded = loading::load(name, settings, &|relative| read_limited(&root.join(relative)))?;
        Ok(Self { root, tasks: loaded.tasks, files: loaded.files, output_cache: loaded.output_cache })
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

impl TasksFile {
    pub fn parse(text: &str) -> Result<Self, Error> {
        let mut file: Self = toml::from_str(text).map_err(|cause| Error::new(cause.to_string()))?;
        if file.output_cache.is_some_and(|cache| !(1..=MAX_CACHE_MB).contains(&cache.max_mb)) {
            return Err(Error::new(format!("max_mb must be from 1 to {MAX_CACHE_MB}")));
        }
        file.include.keys().try_for_each(|name| validate_name(name))?;
        for (name, value) in &file.vars {
            validate_shell_variable(name, value)?;
        }
        for (name, task) in &mut file.tasks {
            validate_name(name)?;
            validate_task(task).map_err(|error| error.in_task(name))?;
        }
        Ok(file)
    }
}

/// Checks what can only be seen once all files are combined.
pub fn validate_all(tasks: &Tasks) -> Result<(), Error> {
    if tasks.is_empty() || tasks.len() > MAX_TASKS {
        return Err(Error::new(format!("expected 1 to {MAX_TASKS} tasks, found {}", tasks.len())));
    }
    reject_shared_outputs(tasks)?;
    graph::validate(tasks)
}

/// Commands read variables as `$name`, so the name must be one that every shell accepts.
fn validate_shell_variable(name: &str, value: &str) -> Result<(), Error> {
    let is_word = name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    if name.is_empty() || !is_word || name.starts_with(|first: char| first.is_ascii_digit()) {
        return Err(Error::new(format!("variable name {name:?} must be a word like MODE or build_mode")));
    }
    match value.contains('\0') {
        true => Err(Error::new(format!("the value of variable '{name}' contains a null character"))),
        false => Ok(()),
    }
}

fn validate_name(name: &str) -> Result<(), Error> {
    let is_allowed = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.:/".contains(&byte);
    let starts_well = name.starts_with(|first: char| first.is_ascii_alphanumeric());
    if starts_well && name.len() <= MAX_NAME_BYTES && name.bytes().all(is_allowed) {
        return Ok(());
    }
    Err(Error::new(format!(
        "name {name:?} must start with a letter or digit, use only letters, digits and -_.:/ \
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
    if task.retries > MAX_RETRIES {
        return Err(Error::new(format!("retries must be at most {MAX_RETRIES}")));
    }
    let platforms = task.only.as_ref().map(Platforms::names);
    if platforms
        .is_some_and(|names| names.is_empty() || names.iter().any(|name| !PLATFORMS.contains(&&**name)))
    {
        return Err(Error::new(format!("only must name one or more of: {}", PLATFORMS.join(", "))));
    }
    task.environment.iter().try_for_each(|name| validate_environment_name(name))?;
    if let Some(name) = task.vars.iter().find(|name| task.environment.contains(*name)) {
        return Err(Error::new(format!("'{name}' cannot be in both 'env' and 'vars'")));
    }
    for path in task.inputs.iter_mut().chain(&mut task.outputs) {
        *path = project_path::normalize(path)?;
    }
    task.inputs.iter().try_for_each(|pattern| files::validate_pattern(pattern))
}

/// Does not repeat the value of `NAME=value` in the message because it may be secret.
fn validate_environment_name(entry: &str) -> Result<(), Error> {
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
