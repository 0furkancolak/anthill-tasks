//! What every decision needs to know, in real and in dry runs.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use crate::config::{Project, Task};
use crate::decision::Reason;
use crate::error::Error;
use crate::files;
use crate::hashing::Hasher;
use crate::producers;
use crate::report::Reporter;
use crate::snapshot::{Results, Snapshot};

pub struct Workspace<'a> {
    pub project: &'a Project,
    pub hasher: Hasher,
    pub reporter: Arc<Reporter>,
    /// Tasks that run even when they are up to date.
    pub forced: BTreeSet<&'a str>,
}

impl Workspace<'_> {
    pub fn root(&self) -> &Path {
        &self.project.root
    }

    /// Takes a snapshot and warns about missing entries in `deps`, even if an input is missing
    /// because of that.
    pub fn snapshot(
        &self,
        name: &str,
        task: &Task,
        results: &Results,
        pending_outputs: &[String],
    ) -> Result<Snapshot, Error> {
        let snapshot = Snapshot::take(self, task, results, pending_outputs);
        let input_files = snapshot.iter().flat_map(|snapshot| snapshot.inputs.keys());
        producers::warn_about_undeclared(&self.project.tasks, name, task, input_files, &self.reporter);
        snapshot
    }

    /// Reasons to run that do not depend on the record of the last run.
    pub fn standing_reasons(&self, name: &str, task: &Task) -> Result<Vec<Reason>, Error> {
        let mut reasons = Vec::new();
        if self.forced.contains(name) {
            reasons.push(Reason::Forced);
        }
        if task.always {
            reasons.push(Reason::AlwaysRuns);
        }
        reasons.extend(self.missing_outputs(task)?.into_iter().map(Reason::OutputMissing));
        Ok(reasons)
    }

    pub fn missing_outputs(&self, task: &Task) -> Result<Vec<String>, Error> {
        let mut missing = Vec::new();
        for output in &task.outputs {
            if !files::exists(self.root(), output)? {
                missing.push(output.clone());
            }
        }
        Ok(missing)
    }
}
