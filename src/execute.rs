//! Brings a single task up to date.

use std::fmt;
use std::path::Path;
use std::process::ExitStatus;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use crate::config::{Project, Task};
use crate::console;
use crate::decision::{self, Decision};
use crate::error::Error;
use crate::files;
use crate::interrupt::Interrupt;
use crate::process::{self, CommandEnd, StopConditions};
use crate::snapshot::{Results, Snapshot, TaskResult};
use crate::state::State;

pub struct Context<'a> {
    pub project: &'a Project,
    pub state: Mutex<State>,
    pub interrupt: Interrupt,
}

pub enum Outcome {
    Ran(TaskResult),
    Skipped(TaskResult),
}

pub enum Failure {
    CommandFailed { position: usize, total: usize, status: ExitStatus },
    TimedOut { seconds: u64 },
    Interrupted,
    OutputsNotCreated(Vec<String>),
    Other(Error),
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
    let root = &context.project.root;
    // Taken before the commands run: an input edited meanwhile then differs from the record next time.
    let snapshot = Snapshot::take(context.project, task, results, &[])?;
    let fingerprint = snapshot.fingerprint(context.project, name);
    let missing = missing_outputs(root, task)?;
    let decision = decision::decide(&snapshot, context.state().get(name), missing, &[]);
    let Decision::Run(reasons) = decision else {
        let outputs = Some(files::hash_outputs(root, &task.outputs)?);
        return Ok(Outcome::Skipped(TaskResult { fingerprint, outputs }));
    };
    context.state().forget(name)?;
    console::line(&format!("run   {name}: {}", decision::describe(&reasons)));
    run_commands(context, name, task)?;
    let missing = missing_outputs(root, task)?;
    if !missing.is_empty() {
        return Err(Failure::OutputsNotCreated(missing));
    }
    // Recording comes last: a task that fails in any step above must run again.
    let outputs = Some(files::hash_outputs(root, &task.outputs)?);
    context.state().record(name, snapshot)?;
    Ok(Outcome::Ran(TaskResult { fingerprint, outputs }))
}

fn run_commands(context: &Context<'_>, name: &str, task: &Task) -> Result<(), Failure> {
    let timeout = task.timeout();
    let stop = StopConditions {
        deadline: timeout.map(|timeout| Instant::now() + timeout),
        interrupt: &context.interrupt,
    };
    for (index, command) in task.commands.iter().enumerate() {
        let end = process::run_shell(command, &context.project.root, name, &stop)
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

pub fn missing_outputs(root: &Path, task: &Task) -> Result<Vec<String>, Error> {
    let mut missing = Vec::new();
    for output in &task.outputs {
        if !files::exists(root, output)? {
            missing.push(output.clone());
        }
    }
    Ok(missing)
}
