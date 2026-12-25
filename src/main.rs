mod cli;
mod completions;
mod config;
mod console;
mod decision;
mod diagram;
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
mod sample;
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
use diagram::DiagramFormat;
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
        Invocation::Completions(shell) => console::line(completions::script(shell).trim_end()),
        Invocation::Run(options) => return run(&options),
    }
    Ok(ExitCode::SUCCESS)
}

fn run(options: &RunOptions) -> Result<ExitCode, Error> {
    let reporter = Arc::new(Reporter::new(options.format));
    match options.mode {
        Mode::Execute => execute(options, &reporter),
        Mode::DryRun => explain(options, &reporter),
        Mode::List => list(options, &reporter),
        Mode::Graph(format) => draw_graph(options, format),
        Mode::Watch => watch::watch(options, &reporter),
        Mode::Init => create_sample(options),
    }
}

fn execute(options: &RunOptions, reporter: &Arc<Reporter>) -> Result<ExitCode, Error> {
    let project = Project::load(&options.file, &options.settings)?;
    let selected = graph::execution_order(&project.tasks, &options.targets)?;
    let lock = StateLock::acquire(&project.root)?;
    let interrupt = Interrupt::listen()?;
    session::run(&project, &selected, options, reporter, &interrupt, &lock).map(session::RunResult::exit_code)
}

fn explain(options: &RunOptions, reporter: &Arc<Reporter>) -> Result<ExitCode, Error> {
    let project = Project::load(&options.file, &options.settings)?;
    let selected = graph::execution_order(&project.tasks, &options.targets)?;
    let workspace = session::open_workspace(&project, &selected, options, reporter);
    plan::explain(&workspace, &selected).map(prognosis_code)
}

fn list(options: &RunOptions, reporter: &Reporter) -> Result<ExitCode, Error> {
    let project = Project::load(&options.file, &options.settings)?;
    graph::execution_order(&project.tasks, &options.targets)?;
    listing::show(&project.tasks, &options.targets, reporter);
    Ok(ExitCode::SUCCESS)
}

fn draw_graph(options: &RunOptions, format: DiagramFormat) -> Result<ExitCode, Error> {
    let project = Project::load(&options.file, &options.settings)?;
    let selected = graph::execution_order(&project.tasks, &options.targets)?;
    console::line(&diagram::draw(&project.tasks, &selected, format));
    Ok(ExitCode::SUCCESS)
}

fn create_sample(options: &RunOptions) -> Result<ExitCode, Error> {
    if !options.targets.is_empty() {
        return Err(Error::new("--init takes no task names, use --file for another file name"));
    }
    sample::create(&options.file)?;
    console::line(&format!("created {}", options.file.display()));
    Ok(ExitCode::SUCCESS)
}

fn prognosis_code(prognosis: Prognosis) -> ExitCode {
    match prognosis {
        Prognosis::CanSucceed => ExitCode::SUCCESS,
        Prognosis::WouldFail => ExitCode::from(EXIT_TASK_FAILED),
    }
}
