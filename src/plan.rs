//! `--dry-run`: explains every decision without running or writing anything.

use crate::config::Task;
use crate::decision::{self, Decision};
use crate::error::Error;
use crate::graph;
use crate::report::Event;
use crate::snapshot::{Results, TaskResult};
use crate::state::State;
use crate::workspace::Workspace;

/// What a dry run predicts for one task.
enum Forecast {
    Decided(Decision),
    /// The real run would report this error instead of running the task.
    Failing(Error),
    /// The real run would never reach the task because these dependencies cannot succeed.
    Blocked(Vec<String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prognosis {
    CanSucceed,
    WouldFail,
}

pub fn explain(workspace: &Workspace<'_>, selected: &[&str]) -> Result<Prognosis, Error> {
    let state = State::load(workspace.root())?;
    let mut plan = Plan { workspace, state, results: Results::new() };
    let width = selected.iter().map(|name| name.len()).max().unwrap_or(0);
    let mut prognosis = Prognosis::CanSucceed;
    for name in selected {
        let Some(task) = workspace.project.tasks.get(*name) else { continue };
        let forecast = plan.forecast(name, task);
        if matches!(forecast, Forecast::Failing(_)) {
            prognosis = Prognosis::WouldFail;
        }
        let (verdict, explanation) = describe(&forecast);
        workspace.reporter.emit(&Event::TaskPlanned { task: name, verdict, explanation, width });
    }
    Ok(prognosis)
}

struct Plan<'a> {
    workspace: &'a Workspace<'a>,
    state: State,
    /// Has no entry for tasks that would fail or never be reached.
    results: Results,
}

impl Plan<'_> {
    fn forecast(&mut self, name: &str, task: &Task) -> Forecast {
        let cannot_succeed = |dependency: &&String| !self.results.contains_key(*dependency);
        let blockers: Vec<String> = task.dependencies.iter().filter(cannot_succeed).cloned().collect();
        if !blockers.is_empty() {
            return Forecast::Blocked(blockers);
        }
        self.decide(name, task).map_or_else(Forecast::Failing, Forecast::Decided)
    }

    /// Outputs of earlier tasks that would run, whose contents are therefore unknown.
    fn pending_outputs(&self, name: &str) -> Vec<String> {
        let tasks = &self.workspace.project.tasks;
        let is_pending = |name: &&str| self.results.get(*name).is_some_and(|result| result.outputs.is_none());
        let pending = graph::upstream(tasks, name).into_iter().filter(is_pending);
        pending.flat_map(|name| tasks[name].outputs.iter().cloned()).collect()
    }

    fn decide(&mut self, name: &str, task: &Task) -> Result<Decision, Error> {
        let pending_outputs = self.pending_outputs(name);
        let current = self.workspace.snapshot(name, task, &self.results, &pending_outputs)?;
        let standing_reasons = self.workspace.standing_reasons(name, task)?;
        let decision = decision::decide(&current, self.state.get(name), standing_reasons, &pending_outputs);
        let outputs = match decision {
            Decision::Skip => Some(self.workspace.hasher.hash_outputs(&task.outputs)?),
            Decision::Run(_) | Decision::Undecided(_) => None,
        };
        let fingerprint = current.fingerprint(self.workspace.project, name);
        self.results.insert(name.to_owned(), TaskResult { fingerprint, outputs });
        Ok(decision)
    }
}

fn describe(forecast: &Forecast) -> (&'static str, String) {
    match forecast {
        Forecast::Decided(Decision::Skip) => ("skip", "up to date".to_owned()),
        Forecast::Decided(Decision::Run(reasons)) => ("run", decision::describe(reasons)),
        Forecast::Decided(Decision::Undecided(names)) => {
            ("maybe", format!("depends on the new outputs of: {}", names.join(", ")))
        }
        Forecast::Failing(error) => ("error", error.to_string()),
        Forecast::Blocked(names) => ("block", format!("cannot run without: {}", names.join(", "))),
    }
}
