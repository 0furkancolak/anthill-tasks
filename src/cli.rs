use std::collections::BTreeMap;
use std::ffi::OsString;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::thread;

use crate::completions::CompletionShell;
use crate::diagram::DiagramFormat;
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
      --set <N=V>    Give a variable of the tasks file another value
  -n, --dry-run      Explain what would run and why, without running anything
  -w, --watch        Run again whenever an input or the tasks file changes
  -k, --keep-going   After a failure, still run tasks that do not depend on it
  -l, --list         Show the tasks with their descriptions and dependencies
      --graph <F>    Show the dependencies as a diagram, F is mermaid or dot
      --force        Run the named tasks (all if none is named) even if unchanged
      --no-cache     Read every file again instead of trusting size and times
      --timings      Show every task duration and the slowest chain of tasks
      --json         Print one JSON object per event instead of text
      --no-progress  Do not show running tasks at the bottom of the terminal
      --init         Write a sample tasks file, never over an existing one
      --completions <S>
                     Show the completion script for S, one of bash, zsh or fish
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
    Completions(CompletionShell),
    Run(RunOptions),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOptions {
    pub file: PathBuf,
    pub jobs: NonZeroUsize,
    pub mode: Mode,
    pub force: bool,
    pub on_failure: OnFailure,
    pub hash_cache: HashCache,
    pub format: Format,
    pub detail: Detail,
    pub progress: ProgressMode,
    /// Values from `--set`.
    pub settings: BTreeMap<String, String>,
    pub targets: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Execute,
    DryRun,
    List,
    Graph(DiagramFormat),
    Watch,
    /// Write a sample tasks file.
    Init,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressMode {
    /// Shown on a terminal.
    Automatic,
    Hidden,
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
            "--set" => {
                let setting = value()?;
                let (name, value) = setting.split_once('=').ok_or_else(|| usage("--set needs NAME=VALUE"))?;
                options.settings.insert(name.to_owned(), value.to_owned());
            }
            "-j" | "--jobs" => options.jobs = parse_jobs(&value()?)?,
            "--graph" => options.set_mode(Mode::Graph(parse_diagram_format(&value()?)?))?,
            "--completions" => return parse_shell(&value()?).map(Invocation::Completions),
            _ => match argument.as_str() {
                "-h" | "--help" => return Ok(Invocation::Help),
                "-V" | "--version" => return Ok(Invocation::Version),
                "-n" | "--dry-run" => options.set_mode(Mode::DryRun)?,
                "-l" | "--list" => options.set_mode(Mode::List)?,
                "-w" | "--watch" => options.set_mode(Mode::Watch)?,
                "--init" => options.set_mode(Mode::Init)?,
                "-k" | "--keep-going" => options.on_failure = OnFailure::KeepGoing,
                "--no-cache" => options.hash_cache = HashCache::Disabled,
                "--no-progress" => options.progress = ProgressMode::Hidden,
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

impl RunOptions {
    fn set_mode(&mut self, mode: Mode) -> Result<(), Error> {
        if self.mode != Mode::Execute && self.mode != mode {
            return Err(usage("options that replace the normal run cannot be combined"));
        }
        self.mode = mode;
        Ok(())
    }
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
        progress: ProgressMode::Automatic,
        settings: BTreeMap::new(),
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

fn parse_diagram_format(value: &str) -> Result<DiagramFormat, Error> {
    match value {
        "mermaid" => Ok(DiagramFormat::Mermaid),
        "dot" => Ok(DiagramFormat::Dot),
        _ => Err(usage(&format!("--graph must be mermaid or dot, not '{value}'"))),
    }
}

fn parse_shell(value: &str) -> Result<CompletionShell, Error> {
    match value {
        "bash" => Ok(CompletionShell::Bash),
        "zsh" => Ok(CompletionShell::Zsh),
        "fish" => Ok(CompletionShell::Fish),
        _ => Err(usage(&format!("--completions must be bash, zsh or fish, not '{value}'"))),
    }
}

fn into_text(argument: OsString) -> Result<String, Error> {
    argument.into_string().map_err(|_| usage("arguments must be valid UTF-8"))
}

fn usage(problem: &str) -> Error {
    Error::new(format!("{problem} (see --help)"))
}
