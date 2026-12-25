//! Brings a single task up to date.

use std::fmt;
use std::process::ExitStatus;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use crate::config::Task;
use crate::decision::{self, Decision};
use crate::error::Error;
use crate::interrupt::Interrupt;
use crate::process::{CommandEnd, Shell, StopConditions};
use crate::report::Event;
use crate::snapshot::{Results, TaskResult};
use crate::state::State;
use crate::workspace::Workspace;

pub struct Context<'a> {
    pub workspace: Workspace<'a>,
    pub state: Mutex<State>,
    pub interrupt: &'a Interrupt,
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
    let workspace = &context.workspace;
    // Taken before the commands run: an input edited meanwhile then differs from the record next time.
    let snapshot = workspace.snapshot(name, task, results, &[])?;
    let fingerprint = snapshot.fingerprint(workspace.project, name);
    let standing_reasons = workspace.standing_reasons(name, task)?;
    let decision = decision::decide(&snapshot, context.state().get(name), standing_reasons, &[]);
    let Decision::Run(reasons) = decision else {
        let outputs = Some(workspace.hasher.hash_outputs(&task.outputs)?);
        return Ok(Outcome::Skipped(TaskResult { fingerprint, outputs }));
    };
    context.state().forget(name)?;
    workspace.reporter.emit(&Event::TaskStarted {
        task: name,
        reasons: reasons.iter().map(ToString::to_string).collect(),
        summary: decision::describe(&reasons),
    });
    run_commands(context, name, task)?;
    let missing = workspace.missing_outputs(task)?;
    if !missing.is_empty() {
        return Err(Failure::OutputsNotCreated(missing));
    }
    // Recording comes last: a task that fails in any step above must run again.
    let outputs = Some(workspace.hasher.hash_outputs(&task.outputs)?);
    context.state().record(name, snapshot)?;
    Ok(Outcome::Ran(TaskResult { fingerprint, outputs }))
}

fn run_commands(context: &Context<'_>, name: &str, task: &Task) -> Result<(), Failure> {
    let timeout = task.timeout();
    let stop = StopConditions {
        deadline: timeout.map(|timeout| Instant::now() + timeout),
        interrupt: context.interrupt,
    };
    let shell = Shell {
        directory: context.workspace.root(),
        task: name,
        reporter: &context.workspace.reporter,
        stop,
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
