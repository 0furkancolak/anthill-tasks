//! Runs independent tasks at the same time, each as soon as its dependencies are done.

use std::io::{self, IsTerminal};
use std::num::NonZeroUsize;
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, Scope};
use std::time::{Duration, Instant};

use crate::cli::{OnFailure, ProgressMode, RunOptions};
use crate::error::Error;
use crate::execute::{self, Context, Failure, Outcome};
use crate::interrupt::Interrupt;
use crate::report::{Event, Format};
use crate::snapshot::Results;
use crate::state::{State, StateLock};
use crate::summary::{Summary, TaskTime};
use crate::terminal;
use crate::workspace::Workspace;

struct Finished<'a> {
    name: &'a str,
    time: Duration,
    outcome: Result<Outcome, Failure>,
}

struct Scheduler<'c, 'a> {
    context: &'c Context<'a>,
    on_failure: OnFailure,
    /// Tasks not started yet, dependencies first.
    waiting: Vec<&'a str>,
    running: Vec<&'a str>,
    results: Results,
    times: Vec<TaskTime<'a>>,
    interrupted: Vec<&'a str>,
    summary: Summary<'a>,
}

/// Holding the lock is required because the run changes the records.
pub fn run<'a>(
    workspace: Workspace<'a>,
    selected: &[&'a str],
    options: &RunOptions,
    interrupt: &'a Interrupt,
    _lock: &StateLock,
) -> Result<Summary<'a>, Error> {
    let started = Instant::now();
    let state = State::load(workspace.root())?;
    let tasks = &workspace.project.tasks;
    let context = Context { workspace, state: Mutex::new(state), interrupt };
    let reporter = &context.workspace.reporter;
    let scheduler = Scheduler {
        context: &context,
        on_failure: options.on_failure,
        waiting: selected.to_vec(),
        running: Vec::new(),
        results: Results::new(),
        times: Vec::new(),
        interrupted: Vec::new(),
        summary: Summary::default(),
    };
    let display = is_display_wanted(options).then(|| reporter.show_progress(selected.len()));
    let scheduler = scheduler.run_all(options.jobs);
    drop(display);
    // The tasks are done and recorded, so a lost cache is no reason to report a failure.
    if let Err(error) = context.workspace.hasher.save() {
        reporter.warn(error.to_string());
    }
    let mut summary = scheduler.summary;
    summary.add_unfinished(&[scheduler.interrupted, scheduler.waiting].concat(), tasks);
    summary.add_times(scheduler.times, selected, tasks);
    summary.interrupted_by = interrupt.received().filter(|_| !summary.not_finished.is_empty());
    summary.seconds = started.elapsed().as_secs_f64();
    reporter.emit(&Event::RunFinished { summary: &summary, detail: options.detail });
    Ok(summary)
}

fn is_display_wanted(options: &RunOptions) -> bool {
    let is_possible = io::stdout().is_terminal() && terminal::is_in_foreground();
    options.format == Format::Text && options.progress == ProgressMode::Automatic && is_possible
}

impl<'c, 'a> Scheduler<'c, 'a> {
    fn run_all(mut self, jobs: NonZeroUsize) -> Self {
        let (sender, receiver) = mpsc::channel();
        thread::scope(|scope| {
            self.start_ready(scope, jobs, &sender);
            while !self.running.is_empty() {
                self.finish_one(&receiver);
                self.start_ready(scope, jobs, &sender);
            }
        });
        self
    }

    fn start_ready<'scope>(
        &mut self,
        scope: &'scope Scope<'scope, '_>,
        jobs: NonZeroUsize,
        sender: &Sender<Finished<'a>>,
    ) where
        'a: 'scope,
        'c: 'scope,
    {
        while self.running.len() < jobs.get() && !self.is_stopping() {
            let Some(position) = self.next_position() else { return };
            let name = self.waiting.remove(position);
            self.running.push(name);
            self.start(scope, name, sender.clone());
        }
    }

    fn start<'scope>(&self, scope: &'scope Scope<'scope, '_>, name: &'a str, sender: Sender<Finished<'a>>)
    where
        'a: 'scope,
        'c: 'scope,
    {
        let context = self.context;
        let task = &context.workspace.project.tasks[name];
        let result_of = |name: &String| self.results.get(name).map(|result| (name.clone(), result.clone()));
        let results: Results = task.dependencies.iter().filter_map(result_of).collect();
        scope.spawn(move || {
            let started = Instant::now();
            let outcome = execute::bring_up_to_date(context, name, task, &results);
            // The receiver outlives every worker, so sending cannot fail.
            let _ = sender.send(Finished { name, time: started.elapsed(), outcome });
        });
    }

    fn finish_one(&mut self, receiver: &Receiver<Finished<'a>>) {
        let Ok(Finished { name, time, outcome }) = receiver.recv() else { return };
        self.running.retain(|running| *running != name);
        let reporter = &self.context.workspace.reporter;
        let seconds = time.as_secs_f64();
        match outcome {
            Ok(Outcome::Ran(result)) => {
                self.summary.ran += 1;
                self.results.insert(name.to_owned(), result);
                self.times.push(TaskTime { task: name, seconds });
                reporter.emit(&Event::TaskFinished { task: name, seconds });
            }
            Ok(Outcome::Restored(result)) => {
                self.summary.restored += 1;
                self.results.insert(name.to_owned(), result);
            }
            Ok(Outcome::Skipped { result, reason }) => {
                self.summary.skipped += 1;
                self.results.insert(name.to_owned(), result);
                reporter.emit(&Event::TaskSkipped { task: name, reason: &reason });
            }
            Err(failure) => {
                self.times.push(TaskTime { task: name, seconds });
                match failure {
                    Failure::Interrupted => self.interrupted.push(name),
                    _ => self.summary.failed.push(name),
                }
                reporter.emit(&Event::TaskFailed { task: name, error: failure.to_string(), seconds });
            }
        }
    }

    /// Interactive tasks need the terminal for themselves. They wait until nothing else can run.
    fn next_position(&self) -> Option<usize> {
        let tasks = &self.context.workspace.project.tasks;
        if self.running.iter().any(|name| tasks[*name].interactive) {
            return None;
        }
        let is_interactive = |name: &str| tasks[name].interactive;
        let normal = self.waiting.iter().position(|name| self.is_ready(name) && !is_interactive(name));
        normal.or_else(|| match self.running.is_empty() {
            true => self.waiting.iter().position(|name| self.is_ready(name)),
            false => None,
        })
    }

    fn is_ready(&self, name: &str) -> bool {
        let dependencies = &self.context.workspace.project.tasks[name].dependencies;
        dependencies.iter().all(|dependency| self.results.contains_key(dependency))
    }

    fn is_stopping(&self) -> bool {
        // After a failure the tasks that are already running may still finish.
        let stops_on_failure = self.on_failure == OnFailure::Stop && !self.summary.failed.is_empty();
        stops_on_failure || self.context.interrupt.received().is_some()
    }
}
