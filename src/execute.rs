//! Brings a single task up to date.

use std::fmt;
use std::process::ExitStatus;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use crate::config::Task;
use crate::decision::{self, Decision, Reason};
use crate::error::Error;
use crate::interrupt::Interrupt;
use crate::output_store::{OutputStore, Stored};
use crate::process::{CommandEnd, Connection, Shell, StopConditions};
use crate::report::Event;
use crate::snapshot::{Results, Snapshot, TaskResult};
use crate::state::{Record, State};
use crate::workspace::Workspace;

pub struct Context<'a> {
    pub workspace: Workspace<'a>,
    pub state: Mutex<State>,
    pub interrupt: &'a Interrupt,
}

pub enum Outcome {
    Ran(TaskResult),
    /// The outputs came from the output cache.
    Restored(TaskResult),
    Skipped {
        result: TaskResult,
        reason: String,
    },
}

pub enum Failure {
    CommandFailed { position: usize, total: usize, status: ExitStatus },
    TimedOut { seconds: u64 },
    Interrupted,
    OutputsNotCreated(Vec<String>),
    Other(Error),
}

impl Failure {
    fn is_worth_a_retry(&self) -> bool {
        matches!(self, Self::CommandFailed { .. } | Self::TimedOut { .. } | Self::OutputsNotCreated(_))
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self::Other(error)
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // The command text is left out because it may contain secrets.
            Self::CommandFailed { position, total, status } => {
                write!(formatter, "command {position} of {total} failed ({status})")
            }
            Self::TimedOut { seconds } => write!(formatter, "timed out after {seconds} s"),
            Self::Interrupted => formatter.write_str("interrupted"),
            Self::OutputsNotCreated(paths) => {
                write!(formatter, "commands succeeded but did not create: {}", paths.join(", "))
            }
            Self::Other(error) => error.fmt(formatter),
        }
    }
}

impl Context<'_> {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// `results` must contain every dependency of the task.
pub fn bring_up_to_date(
    context: &Context<'_>,
    name: &str,
    task: &Task,
    results: &Results,
) -> Result<Outcome, Failure> {
    if let Some(reason) = task.exclusion() {
        return Ok(Outcome::Skipped { result: TaskResult::excluded(), reason });
    }
    let workspace = &context.workspace;
    // Taken before the commands run: an input edited meanwhile then differs from the record next time.
    let snapshot = workspace.snapshot(name, task, results, &[])?;
    let fingerprint = snapshot.fingerprint(workspace.project, name);
    let record = context.state().get(name).cloned();
    let standing_reasons = workspace.standing_reasons(name, task, record.as_ref())?;
    let recorded = record.as_ref().map(|record| &record.snapshot);
    let Decision::Run(reasons) = decision::decide(&snapshot, recorded, standing_reasons, &[]) else {
        let outputs = Some(workspace.hasher.hash_outputs(&task.outputs)?);
        let result = TaskResult { fingerprint, outputs };
        return Ok(Outcome::Skipped { result, reason: "up to date".to_owned() });
    };
    context.state().forget(name)?;
    let is_restored = restore(context, name, task, &snapshot, &reasons)?;
    if !is_restored {
        workspace.reporter.emit(&Event::TaskStarted {
            task: name,
            reasons: reasons.iter().map(ToString::to_string).collect(),
            summary: decision::describe(&reasons),
        });
        run_attempts(context, name, task)?;
    }
    // Recording comes last: a task that fails in any step above must run again.
    let outputs = Some(workspace.hasher.hash_outputs(&task.outputs)?);
    let record = Record { outputs: outputs.clone(), snapshot };
    context.state().record(name, record.clone())?;
    let result = TaskResult { fingerprint, outputs };
    if is_restored {
        return Ok(Outcome::Restored(result));
    }
    store(context, name, task, &record.snapshot);
    Ok(Outcome::Ran(result))
}

/// Returns whether the outputs came from the output cache. A failure there is no reason to give
/// up, because the task can still run.
fn restore(
    context: &Context<'_>,
    name: &str,
    task: &Task,
    snapshot: &Snapshot,
    reasons: &[Reason],
) -> Result<bool, Error> {
    let workspace = &context.workspace;
    let stored = workspace.find_stored(name, task, snapshot, reasons)?;
    let (Some(stored), Some(store)) = (stored, &workspace.output_store) else { return Ok(false) };
    if let Err(cause) = store.restore(&stored.key, &stored.entry) {
        workspace.reporter.warn(format!("cannot restore the outputs of '{name}': {cause}"));
        return Ok(false);
    }
    workspace.reporter.emit(&Event::TaskRestored { task: name, reason: decision::describe(reasons) });
    Ok(true)
}

/// The task is done and recorded, so problems here are only worth a warning.
fn store(context: &Context<'_>, name: &str, task: &Task, snapshot: &Snapshot) {
    let workspace = &context.workspace;
    let Some(store) = workspace.output_store.as_ref().filter(|_| task.is_cacheable()) else { return };
    let warn =
        |problem: &str| workspace.reporter.warn(format!("cannot cache the outputs of '{name}': {problem}"));
    match OutputStore::key(name, task, snapshot).and_then(|key| store.store(&key, task)) {
        Ok(Stored::Yes) => {}
        Ok(Stored::TooLarge) => warn("they are larger than the whole cache"),
        Err(error) => warn(&error.to_string()),
    }
}

fn run_attempts(context: &Context<'_>, name: &str, task: &Task) -> Result<(), Failure> {
    let attempts = task.retries + 1;
    let mut attempt = 1;
    loop {
        match run_once(context, name, task) {
            Err(failure) if failure.is_worth_a_retry() && attempt < attempts => {
                attempt += 1;
                let error = failure.to_string();
                context.workspace.reporter.emit(&Event::TaskRetried { task: name, error, attempt, attempts });
            }
            result => return result,
        }
    }
}

fn run_once(context: &Context<'_>, name: &str, task: &Task) -> Result<(), Failure> {
    match task.interactive {
        true => {
            let reporter = &context.workspace.reporter;
            reporter.pause_display();
            let result = run_commands(context, name, task);
            reporter.resume_display();
            result?;
        }
        false => run_commands(context, name, task)?,
    }
    let missing = context.workspace.missing_outputs(task)?;
    match missing.is_empty() {
        true => Ok(()),
        false => Err(Failure::OutputsNotCreated(missing)),
    }
}

fn run_commands(context: &Context<'_>, name: &str, task: &Task) -> Result<(), Failure> {
    let timeout = task.timeout();
    let stop = StopConditions {
        deadline: timeout.map(|timeout| Instant::now() + timeout),
        interrupt: context.interrupt,
    };
    let shell = Shell {
        directory: context.workspace.root().join(&task.directory),
        variables: &task.variables,
        task: name,
        reporter: &context.workspace.reporter,
        stop,
        connection: match task.interactive {
            true => Connection::Terminal,
            false => Connection::Captured,
        },
    };
    for (index, command) in task.commands.iter().enumerate() {
        let end = shell
            .run(command)
            .map_err(|cause| Error::new(format!("cannot run command {}: {cause}", index + 1)))?;
        match end {
            CommandEnd::Exited(status) if status.success() => {}
            CommandEnd::Exited(status) => {
                return Err(Failure::CommandFailed {
                    position: index + 1,
                    total: task.commands.len(),
                    status,
                });
            }
            CommandEnd::TimedOut => {
                return Err(Failure::TimedOut { seconds: timeout.unwrap_or_default().as_secs() });
            }
            CommandEnd::Interrupted => return Err(Failure::Interrupted),
        }
    }
    Ok(())
}
