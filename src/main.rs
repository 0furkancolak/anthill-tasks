mod cli;
mod config;
mod console;
mod decision;
mod error;
mod execute;
mod files;
mod graph;
mod hashing;
mod interrupt;
mod listing;
mod plan;
mod process;
mod producers;
mod project_path;
mod report;
mod scheduler;
mod snapshot;
mod state;
mod suggestion;
mod summary;
#[cfg(test)]
mod test_dir;
mod workspace;

use std::collections::BTreeSet;
use std::process::ExitCode;
use std::sync::Arc;

use cli::{HashCache, Invocation, Mode, RunOptions};
use config::Project;
use error::Error;
use hashing::Hasher;
use interrupt::Interrupt;
use plan::Prognosis;
use report::Reporter;
use state::StateLock;
use summary::Summary;
use workspace::Workspace;

const EXIT_TASK_FAILED: u8 = 1;
const EXIT_INVALID_INPUT: u8 = 2;
const EXIT_SIGNAL_BASE: u8 = 128;

fn main() -> ExitCode {
    match cli::parse(std::env::args_os().skip(1)).and_then(dispatch) {
        Ok(code) => code,
        Err(error) => {
            console::error(&error.to_string());
            ExitCode::from(EXIT_INVALID_INPUT)
        }
    }
}

fn dispatch(invocation: Invocation) -> Result<ExitCode, Error> {
    match invocation {
        Invocation::Help => console::line(cli::HELP),
        Invocation::Version => console::line(concat!("anthill-tasks ", env!("CARGO_PKG_VERSION"))),
        Invocation::Run(options) => return run(&options),
    }
    Ok(ExitCode::SUCCESS)
}

fn run(options: &RunOptions) -> Result<ExitCode, Error> {
    let project = Project::load(&options.file)?;
    let selected = graph::execution_order(&project.tasks, &options.targets)?;
    let hasher = match options.hash_cache {
        HashCache::Enabled => Hasher::with_cache(&project.root),
        HashCache::Disabled => Hasher::without_cache(&project.root),
    };
    let workspace = Workspace {
        project: &project,
        hasher,
        reporter: Arc::new(Reporter::new(options.format)),
        forced: forced_tasks(options, &selected),
    };
    match options.mode {
        Mode::List => {
            listing::show(&project.tasks, &options.targets, &workspace.reporter);
            Ok(ExitCode::SUCCESS)
        }
        Mode::DryRun => plan::explain(&workspace, &selected).map(prognosis_code),
        Mode::Execute => {
            let lock = StateLock::acquire(&project.root)?;
            let interrupt = Interrupt::listen()?;
            let summary = scheduler::run(workspace, &selected, options, &interrupt, &lock)?;
            Ok(exit_code(&summary))
        }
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

fn prognosis_code(prognosis: Prognosis) -> ExitCode {
    match prognosis {
        Prognosis::CanSucceed => ExitCode::SUCCESS,
        Prognosis::WouldFail => ExitCode::from(EXIT_TASK_FAILED),
    }
}

fn exit_code(summary: &Summary<'_>) -> ExitCode {
    match summary.interrupted_by {
        Some(signal) => ExitCode::from(EXIT_SIGNAL_BASE.saturating_add(signal)),
        None if !summary.failed.is_empty() => ExitCode::from(EXIT_TASK_FAILED),
        None => ExitCode::SUCCESS,
    }
}
