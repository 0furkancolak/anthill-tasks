//! Runs independent tasks at the same time, each as soon as its dependencies are done.

use std::num::NonZeroUsize;
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, Scope};

use crate::console;
use crate::error::Error;
use crate::execute::{self, Context, Failure, Outcome};
use crate::interrupt::Interrupt;
use crate::snapshot::Results;
use crate::state::{State, StateLock};
use crate::workspace::Workspace;

#[derive(Default)]
pub struct Summary {
    pub ran: usize,
    pub skipped: usize,
    pub failed: usize,
    pub not_finished: usize,
    pub interrupted_by: Option<u8>,
}

struct Finished<'a> {
    name: &'a str,
    outcome: Result<Outcome, Failure>,
}

struct Scheduler<'a> {
    context: &'a Context<'a>,
    /// Tasks not started yet, dependencies first.
    waiting: Vec<&'a str>,
    running: usize,
    results: Results,
    summary: Summary,
}

pub fn run(workspace: Workspace<'_>, selected: &[&str], jobs: NonZeroUsize) -> Result<Summary, Error> {
    let _lock = StateLock::acquire(workspace.root())?;
    let state = State::load(workspace.root())?;
    let interrupt = Interrupt::listen()
        .map_err(|cause| Error::new(format!("cannot listen for interrupt signals: {cause}")))?;
    let context = Context { workspace, state: Mutex::new(state), interrupt };
    let scheduler = Scheduler {
        context: &context,
        waiting: selected.to_vec(),
        running: 0,
        results: Results::new(),
        summary: Summary::default(),
    };
    let mut summary = scheduler.run_all(jobs);
    summary.not_finished = selected.len() - summary.ran - summary.skipped - summary.failed;
    summary.interrupted_by = context.interrupt.received().filter(|_| summary.not_finished > 0);
    report(&summary);
    Ok(summary)
}

impl<'a> Scheduler<'a> {
    fn run_all(mut self, jobs: NonZeroUsize) -> Summary {
        let (sender, receiver) = mpsc::channel();
        thread::scope(|scope| {
            self.start_ready(scope, jobs, &sender);
            while self.running > 0 {
                self.finish_one(&receiver);
                self.start_ready(scope, jobs, &sender);
            }
        });
        self.summary
    }

    fn start_ready<'scope>(
        &mut self,
        scope: &'scope Scope<'scope, '_>,
        jobs: NonZeroUsize,
        sender: &Sender<Finished<'a>>,
    ) where
        'a: 'scope,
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
    {
        let context = self.context;
        let task = &context.workspace.project.tasks[name];
        let result_of = |name: &String| self.results.get(name).map(|result| (name.clone(), result.clone()));
        let results: Results = task.dependencies.iter().filter_map(result_of).collect();
        scope.spawn(move || {
            let outcome = execute::bring_up_to_date(context, name, task, &results);
            // The receiver outlives every worker, so sending cannot fail.
            let _ = sender.send(Finished { name, outcome });
        });
    }

    fn finish_one(&mut self, receiver: &Receiver<Finished<'a>>) {
        let Ok(Finished { name, outcome }) = receiver.recv() else { return };
        self.running -= 1;
        match outcome {
            Ok(Outcome::Ran(result)) => {
                self.summary.ran += 1;
                self.results.insert(name.to_owned(), result);
                console::line(&format!("done  {name}"));
            }
            Ok(Outcome::Skipped(result)) => {
                self.summary.skipped += 1;
                self.results.insert(name.to_owned(), result);
                console::line(&format!("skip  {name}: up to date"));
            }
            Err(failure) => {
                if !matches!(failure, Failure::Interrupted) {
                    self.summary.failed += 1;
                }
                console::error(&format!("task '{name}': {failure}"));
            }
        }
    }

    fn is_ready(&self, name: &str) -> bool {
        let dependencies = &self.context.workspace.project.tasks[name].dependencies;
        dependencies.iter().all(|dependency| self.results.contains_key(dependency))
    }

    /// Running tasks are allowed to finish after a failure, but nothing new starts.
    fn is_stopping(&self) -> bool {
        self.summary.failed > 0 || self.context.interrupt.received().is_some()
    }
}

fn report(summary: &Summary) {
    let Summary { ran, skipped, failed, not_finished, .. } = summary;
    let mut line = format!("{ran} ran, {skipped} skipped");
    if *failed > 0 {
        line.push_str(&format!(", {failed} failed"));
    }
    if *not_finished > 0 {
        line.push_str(&format!(", {not_finished} not finished"));
    }
    console::line(&line);
}
