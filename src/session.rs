//! Prepares and performs one run of the selected tasks.

use std::collections::BTreeSet;
use std::process::ExitCode;
use std::sync::Arc;

use crate::cli::{HashCache, RunOptions};
use crate::config::Project;
use crate::error::Error;
use crate::hashing::Hasher;
use crate::interrupt::Interrupt;
use crate::output_store::OutputStore;
use crate::report::Reporter;
use crate::scheduler;
use crate::state::StateLock;
use crate::summary::Summary;
use crate::workspace::Workspace;

pub const EXIT_TASK_FAILED: u8 = 1;
const EXIT_SIGNAL_BASE: u8 = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunResult {
    Succeeded,
    Failed,
    Interrupted(u8),
}

impl RunResult {
    pub fn exit_code(self) -> ExitCode {
        match self {
            Self::Succeeded => ExitCode::SUCCESS,
            Self::Failed => ExitCode::from(EXIT_TASK_FAILED),
            Self::Interrupted(signal) => ExitCode::from(EXIT_SIGNAL_BASE.saturating_add(signal)),
        }
    }

    fn of(summary: &Summary<'_>) -> Self {
        match summary.interrupted_by {
            Some(signal) => Self::Interrupted(signal),
            None if !summary.failed.is_empty() => Self::Failed,
            None => Self::Succeeded,
        }
    }
}

pub fn run(
    project: &Project,
    selected: &[&str],
    options: &RunOptions,
    reporter: &Arc<Reporter>,
    interrupt: &Interrupt,
    lock: &StateLock,
) -> Result<RunResult, Error> {
    let workspace = open_workspace(project, selected, options, reporter);
    let summary = scheduler::run(workspace, selected, options, interrupt, lock)?;
    Ok(RunResult::of(&summary))
}

pub fn open_workspace<'a>(
    project: &'a Project,
    selected: &[&'a str],
    options: &RunOptions,
    reporter: &Arc<Reporter>,
) -> Workspace<'a> {
    let hasher = match options.hash_cache {
        HashCache::Enabled => Hasher::with_cache(&project.root),
        HashCache::Disabled => Hasher::without_cache(&project.root),
    };
    Workspace {
        project,
        hasher,
        reporter: Arc::clone(reporter),
        output_store: project.output_cache.map(|settings| OutputStore::new(&project.root, settings)),
        forced: forced_tasks(options, selected),
    }
}

/// Named tasks are forced without their dependencies, which are only there because they are needed.
fn forced_tasks<'a>(options: &RunOptions, selected: &[&'a str]) -> BTreeSet<&'a str> {
    let is_named =
        |name: &&str| options.targets.is_empty() || options.targets.iter().any(|target| target == name);
    match options.force {
        true => selected.iter().copied().filter(is_named).collect(),
        false => BTreeSet::new(),
    }
}
