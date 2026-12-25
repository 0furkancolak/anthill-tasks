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
mod live;
mod loading;
mod output_store;
mod plan;
mod process;
mod producers;
mod project_path;
mod report;
mod scheduler;
mod session;
mod snapshot;
mod state;
mod suggestion;
mod summary;
mod terminal;
#[cfg(test)]
mod test_dir;
mod watch;
mod workspace;

use std::process::ExitCode;
use std::sync::Arc;

use cli::{Invocation, Mode, RunOptions};
use config::Project;
use error::Error;
use interrupt::Interrupt;
use plan::Prognosis;
use report::Reporter;
use session::EXIT_TASK_FAILED;
use state::StateLock;

const EXIT_INVALID_INPUT: u8 = 2;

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
    let reporter = Arc::new(Reporter::new(options.format));
    if options.mode == Mode::Watch {
        return watch::watch(options, &reporter);
    }
    let project = Project::load(&options.file, &options.settings)?;
    let selected = graph::execution_order(&project.tasks, &options.targets)?;
    match options.mode {
        Mode::List => {
            listing::show(&project.tasks, &options.targets, &reporter);
            Ok(ExitCode::SUCCESS)
        }
        Mode::DryRun => {
            let workspace = session::open_workspace(&project, &selected, options, &reporter);
            plan::explain(&workspace, &selected).map(prognosis_code)
        }
        Mode::Execute | Mode::Watch => {
            let lock = StateLock::acquire(&project.root)?;
            let interrupt = Interrupt::listen()?;
            session::run(&project, &selected, options, &reporter, &interrupt, &lock)
                .map(session::RunResult::exit_code)
        }
    }
}

fn prognosis_code(prognosis: Prognosis) -> ExitCode {
    match prognosis {
        Prognosis::CanSucceed => ExitCode::SUCCESS,
        Prognosis::WouldFail => ExitCode::from(EXIT_TASK_FAILED),
    }
}
