//! Runs independent tasks at the same time, each as soon as its dependencies are done.

use std::num::NonZeroUsize;
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, Scope};
use std::time::{Duration, Instant};

use crate::cli::{OnFailure, RunOptions};
use crate::console;
use crate::error::Error;
use crate::execute::{self, Context, Failure, Outcome};
use crate::interrupt::Interrupt;
use crate::snapshot::Results;
use crate::state::{State, StateLock};
use crate::summary::{self, Summary};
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
    running: usize,
    results: Results,
    summary: Summary<'a>,
}

pub fn run<'a>(
    workspace: Workspace<'a>,
    selected: &[&'a str],
    options: &RunOptions,
) -> Result<Summary<'a>, Error> {
    let started = Instant::now();
    let _lock = StateLock::acquire(workspace.root())?;
    let state = State::load(workspace.root())?;
    let interrupt = Interrupt::listen()
        .map_err(|cause| Error::new(format!("cannot listen for interrupt signals: {cause}")))?;
    let tasks = &workspace.project.tasks;
    let context = Context { workspace, state: Mutex::new(state), interrupt };
    let scheduler = Scheduler {
        context: &context,
        on_failure: options.on_failure,
        waiting: selected.to_vec(),
        running: 0,
        results: Results::new(),
        summary: Summary::default(),
    };
    let mut summary = scheduler.run_all(options.jobs);
    // The tasks are done and recorded, so a lost cache is no reason to report a failure.
    if let Err(error) = context.workspace.hasher.save() {
        console::warning(&error.to_string());
    }
    summary.interrupted_by = context.interrupt.received().filter(|_| !summary.not_finished.is_empty());
    summary.total_time = started.elapsed();
    Ok(summary.print(tasks))
}

impl<'c, 'a> Scheduler<'c, 'a> {
    fn run_all(mut self, jobs: NonZeroUsize) -> Summary<'a> {
        let (sender, receiver) = mpsc::channel();
        thread::scope(|scope| {
            self.start_ready(scope, jobs, &sender);
            while self.running > 0 {
                self.finish_one(&receiver);
                self.start_ready(scope, jobs, &sender);
            }
        });
        self.summary.not_finished.append(&mut self.waiting);
        self.summary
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
        while self.running < jobs.get() && !self.is_stopping() {
            let Some(position) = self.waiting.iter().position(|name| self.is_ready(name)) else { return };
            let name = self.waiting.remove(position);
            self.running += 1;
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
        self.running -= 1;
        match outcome {
            Ok(Outcome::Ran(result)) => {
                self.summary.ran += 1;
                self.results.insert(name.to_owned(), result);
                self.summary.times.push((name, time));
                console::line(&format!("done  {name} ({})", summary::seconds(time)));
            }
            Ok(Outcome::Skipped(result)) => {
                self.summary.skipped += 1;
                self.results.insert(name.to_owned(), result);
                console::line(&format!("skip  {name}: up to date"));
            }
            Err(failure) => {
                self.summary.times.push((name, time));
                match failure {
                    Failure::Interrupted => self.summary.not_finished.push(name),
                    _ => self.summary.failed.push(name),
                }
                console::error(&format!("task '{name}': {failure}"));
            }
        }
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
