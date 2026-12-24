//! What every decision needs to know, in real and in dry runs.

use std::collections::BTreeSet;
use std::path::Path;

use crate::config::{Project, Task};
use crate::decision::Reason;
use crate::error::Error;
use crate::files;
use crate::hashing::Hasher;

pub struct Workspace<'a> {
    pub project: &'a Project,
    pub hasher: Hasher,
    /// Tasks that run even when they are up to date.
    pub forced: BTreeSet<&'a str>,
}

impl Workspace<'_> {
    pub fn root(&self) -> &Path {
        &self.project.root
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
