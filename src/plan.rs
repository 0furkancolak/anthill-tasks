//! `--dry-run`: explains every decision without running or writing anything.

use crate::config::{Project, Task};
use crate::console;
use crate::decision::{self, Decision};
use crate::error::Error;
use crate::execute;
use crate::files;
use crate::snapshot::{Results, Snapshot, TaskResult};
use crate::state::State;

pub fn explain(project: &Project, selected: &[&str]) -> Result<(), Error> {
    let state = State::load(&project.root)?;
    let mut plan = Plan { project, state, results: Results::new(), pending_outputs: Vec::new() };
    let width = selected.iter().map(|name| name.len()).max().unwrap_or(0);
    for name in selected {
        let Some(task) = project.tasks.get(*name) else { continue };
        let decision = plan.visit(name, task).map_err(|error| error.in_task(name))?;
        console::line(&describe(name, &decision, width));
    }
    Ok(())
}

struct Plan<'a> {
    project: &'a Project,
    state: State,
    results: Results,
    /// Outputs of the tasks that would run, whose contents are therefore unknown.
    pending_outputs: Vec<String>,
}

impl Plan<'_> {
    fn visit(&mut self, name: &str, task: &Task) -> Result<Decision, Error> {
        let root = &self.project.root;
        let current = Snapshot::take(self.project, task, &self.results, &self.pending_outputs)?;
        let missing = execute::missing_outputs(root, task)?;
        let decision = decision::decide(&current, self.state.get(name), missing, &self.pending_outputs);
        let outputs = match decision {
            Decision::Skip => Some(files::hash_outputs(root, &task.outputs)?),
            Decision::Run(_) | Decision::Undecided(_) => {
                self.pending_outputs.extend(task.outputs.iter().cloned());
                None
            }
        };
        let fingerprint = current.fingerprint(self.project, name);
        self.results.insert(name.to_owned(), TaskResult { fingerprint, outputs });
        Ok(decision)
    }
}

fn describe(name: &str, decision: &Decision, width: usize) -> String {
    let (verdict, explanation) = match decision {
        Decision::Skip => ("skip", "up to date".to_owned()),
        Decision::Run(reasons) => ("run", decision::describe(reasons)),
        Decision::Undecided(names) => {
            ("maybe", format!("depends on the new outputs of: {}", names.join(", ")))
        }
    };
    format!("{verdict:<5}  {name:<width$}  {explanation}")
}
