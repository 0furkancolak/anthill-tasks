use std::ffi::OsString;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::thread;

use crate::error::Error;
use crate::report::Format;
use crate::summary::Detail;

#[cfg(test)]
mod tests;

pub const HELP: &str = "\
Runs the tasks of a TOML file, skipping those that are unchanged.

Usage: anthill-tasks [OPTIONS] [TASK]...

Without a TASK every task is considered. Dependencies are always included.

Options:
  -f, --file <PATH>  Tasks file (default: tasks.toml)
  -j, --jobs <N>     Tasks to run at the same time (default: number of CPUs)
  -n, --dry-run      Explain what would run and why, without running anything
  -k, --keep-going   After a failure, still run tasks that do not depend on it
  -l, --list         Show the tasks with their descriptions and dependencies
      --force        Run the named tasks (all if none is named) even if unchanged
      --no-cache     Read every file again instead of trusting size and times
      --timings      Show every task duration and the slowest chain of tasks
      --json         Print one JSON object per event instead of text
  -h, --help         Show this help
  -V, --version      Show the version

Everything a task prints, including its error output, goes to standard output
in the order it was written. Standard error only carries messages of
anthill-tasks itself.";

const DEFAULT_FILE: &str = "tasks.toml";

#[derive(Debug, PartialEq, Eq)]
pub enum Invocation {
    Help,
    Version,
    Run(RunOptions),
}

#[derive(Debug, PartialEq, Eq)]
pub struct RunOptions {
    pub file: PathBuf,
    pub jobs: NonZeroUsize,
    pub mode: Mode,
    pub force: bool,
    pub on_failure: OnFailure,
    pub hash_cache: HashCache,
    pub format: Format,
    pub detail: Detail,
    pub targets: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Execute,
    DryRun,
    List,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnFailure {
    Stop,
    KeepGoing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashCache {
    Enabled,
    Disabled,
}

pub fn parse(arguments: impl Iterator<Item = OsString>) -> Result<Invocation, Error> {
    let mut arguments = arguments.map(into_text);
    let mut options = default_options();
    while let Some(argument) = arguments.next().transpose()? {
        let (flag, inline_value) = split_value(&argument);
        let mut value = || match inline_value {
            Some(value) => Ok(value.to_owned()),
            None => arguments.next().unwrap_or_else(|| Err(usage(&format!("{flag} needs a value")))),
        };
        match flag {
            "-f" | "--file" => options.file = PathBuf::from(value()?),
            "-j" | "--jobs" => options.jobs = parse_jobs(&value()?)?,
            _ => match argument.as_str() {
                "-h" | "--help" => return Ok(Invocation::Help),
                "-V" | "--version" => return Ok(Invocation::Version),
                "-n" | "--dry-run" => options.mode = Mode::DryRun,
                "-l" | "--list" => options.mode = Mode::List,
                "-k" | "--keep-going" => options.on_failure = OnFailure::KeepGoing,
                "--no-cache" => options.hash_cache = HashCache::Disabled,
                "--json" => options.format = Format::Json,
                "--timings" => options.detail = Detail::Timings,
                "--force" => options.force = true,
                other if other.starts_with('-') => return Err(usage(&format!("unknown option '{other}'"))),
                _ => options.targets.push(argument),
            },
        }
    }
    Ok(Invocation::Run(options))
}

fn default_options() -> RunOptions {
    RunOptions {
        file: PathBuf::from(DEFAULT_FILE),
        jobs: thread::available_parallelism().unwrap_or(NonZeroUsize::MIN),
        mode: Mode::Execute,
        force: false,
        on_failure: OnFailure::Stop,
        hash_cache: HashCache::Enabled,
        format: Format::Text,
        detail: Detail::Brief,
        targets: Vec::new(),
    }
}

/// Separates `--jobs=4` and `-j4` into the option and its value.
fn split_value(argument: &str) -> (&str, Option<&str>) {
    if argument.starts_with("--") {
        return argument.split_once('=').map_or((argument, None), |(flag, value)| (flag, Some(value)));
    }
    for flag in ["-f", "-j"] {
        if let Some(value) = argument.strip_prefix(flag).filter(|value| !value.is_empty()) {
            return (flag, Some(value));
        }
    }
    (argument, None)
}

fn parse_jobs(value: &str) -> Result<NonZeroUsize, Error> {
    value.parse().map_err(|_| usage(&format!("--jobs must be a whole number from 1 up, not '{value}'")))
}

fn into_text(argument: OsString) -> Result<String, Error> {
    argument.into_string().map_err(|_| usage("arguments must be valid UTF-8"))
}

fn usage(problem: &str) -> Error {
    Error::new(format!("{problem} (see --help)"))
}
