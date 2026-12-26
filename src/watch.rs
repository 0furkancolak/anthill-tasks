//! `--watch`: runs the tasks again whenever their inputs or the tasks file change.
//!
//! The files are looked at in intervals. That works the same on every platform and file system,
//! and the hash cache already shows that looking at size and times is cheap.

use std::collections::BTreeMap;
use std::fs;
use std::process::ExitCode;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::cli::RunOptions;
use crate::config::Project;
use crate::error::Error;
use crate::hashing::Identity;
use crate::interrupt::Interrupt;
use crate::report::{Event, Reporter};
use crate::session::{self, RunResult};
use crate::snapshot::is_covered;
use crate::state::StateLock;
use crate::{files, graph};

const SHORTEST_INTERVAL: Duration = Duration::from_millis(200);
const LONGEST_INTERVAL: Duration = Duration::from_secs(5);
/// Looking at the files takes at most this fraction of the time.
const INTERVAL_PER_SCAN: u32 = 10;
const INTERRUPT_CHECK_INTERVAL: Duration = Duration::from_millis(50);

/// The watched files with what identifies their current version.
type Scan = BTreeMap<String, Identity>;

pub fn watch(options: &RunOptions, reporter: &Arc<Reporter>) -> Result<ExitCode, Error> {
    let mut options = options.clone();
    let mut project = Project::load(&options.file, &options.settings)?;
    graph::execution_order(&project.tasks, &options.targets)?;
    let lock = StateLock::acquire(&project.root)?;
    let interrupt = Interrupt::listen()?;
    loop {
        let selected = graph::execution_order(&project.tasks, &options.targets)?;
        // Taken before the run, so that a change during the run starts another one.
        let mut seen = scan(&project, &selected);
        let result = session::run(&project, &selected, &options, reporter, &interrupt, &lock)?;
        if let RunResult::Interrupted(_) = result {
            return Ok(result.exit_code());
        }
        options.force = false;
        project = loop {
            reporter.emit(&Event::Watching { files: seen.len() });
            let now = match wait_for_change(&project, &selected, &seen, &interrupt) {
                Ok(now) => now,
                Err(signal) => return Ok(RunResult::Interrupted(signal).exit_code()),
            };
            reporter.emit(&Event::FilesChanged { files: differences(&seen, &now) });
            match load_valid(&options) {
                Ok(project) => break project,
                Err(error) => reporter.error(&error),
            }
            seen = now;
        };
    }
}

/// Also checks that the targets still exist.
fn load_valid(options: &RunOptions) -> Result<Project, Error> {
    let project = Project::load(&options.file, &options.settings)?;
    graph::execution_order(&project.tasks, &options.targets)?;
    Ok(project)
}

/// Waits until the files differ from `seen` and have stopped changing. Fails with the number of
/// the signal that interrupted the wait.
fn wait_for_change(
    project: &Project,
    selected: &[&str],
    seen: &Scan,
    interrupt: &Interrupt,
) -> Result<Scan, u8> {
    let mut previous = seen.clone();
    loop {
        let started = Instant::now();
        let now = scan(project, selected);
        if now != *seen && now == previous {
            return Ok(now);
        }
        previous = now;
        let interval = started.elapsed() * INTERVAL_PER_SCAN;
        sleep(interval.clamp(SHORTEST_INTERVAL, LONGEST_INTERVAL), interrupt)?;
    }
}

fn sleep(duration: Duration, interrupt: &Interrupt) -> Result<(), u8> {
    let end = Instant::now() + duration;
    while Instant::now() < end {
        if let Some(signal) = interrupt.received() {
            return Err(signal);
        }
        thread::sleep(INTERRUPT_CHECK_INTERVAL);
    }
    Ok(())
}

/// Outputs are left out: tasks write them, and a run would otherwise always cause the next one.
fn scan(project: &Project, selected: &[&str]) -> Scan {
    let outputs: Vec<String> = project.tasks.values().flat_map(|task| task.outputs.iter().cloned()).collect();
    let tasks = selected.iter().filter_map(|name| project.tasks.get(*name));
    let patterns = tasks.filter(|task| task.exclusion().is_none()).flat_map(|task| &task.inputs);
    // Files that cannot be read now are reported by the run itself.
    let matches = patterns.filter_map(|pattern| files::expand_input(&project.root, pattern).ok().flatten());
    let inputs = matches.flatten().filter(|path| !is_covered(path, &outputs));
    let identify = |path: String| {
        let full_path = project.root.join(&path);
        let metadata = fs::metadata(&full_path).ok()?;
        Some((path, Identity::of(&full_path, &metadata).ok()?))
    };
    inputs.chain(project.files.iter().cloned()).filter_map(identify).collect()
}

fn differences(before: &Scan, now: &Scan) -> Vec<String> {
    let mut names: Vec<&String> = before.keys().chain(now.keys()).collect();
    names.sort();
    names.dedup();
    names.into_iter().filter(|name| before.get(*name) != now.get(*name)).cloned().collect()
}
