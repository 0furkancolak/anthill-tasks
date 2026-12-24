mod cli;
mod config;
mod console;
mod decision;
mod error;
mod execute;
mod files;
mod graph;
mod interrupt;
mod plan;
mod process;
mod project_path;
mod scheduler;
mod snapshot;
mod state;
#[cfg(test)]
mod test_dir;

use std::process::ExitCode;

use cli::{Invocation, Mode, RunOptions};
use config::Project;
use error::Error;
use plan::Prognosis;
use scheduler::Summary;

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
    match options.mode {
        Mode::DryRun => plan::explain(&project, &selected).map(prognosis_code),
        Mode::Execute => scheduler::run(&project, &selected, options.jobs).map(|summary| exit_code(&summary)),
    }
}

fn prognosis_code(prognosis: Prognosis) -> ExitCode {
    match prognosis {
        Prognosis::CanSucceed => ExitCode::SUCCESS,
        Prognosis::WouldFail => ExitCode::from(EXIT_TASK_FAILED),
    }
}

fn exit_code(summary: &Summary) -> ExitCode {
    match summary.interrupted_by {
        Some(signal) => ExitCode::from(EXIT_SIGNAL_BASE.saturating_add(signal)),
        None if summary.failed > 0 => ExitCode::from(EXIT_TASK_FAILED),
        None => ExitCode::SUCCESS,
    }
}
