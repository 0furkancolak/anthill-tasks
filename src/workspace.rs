//! What every decision needs to know, in real and in dry runs.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use crate::config::{Project, Task};
use crate::decision::Reason;
use crate::error::Error;
use crate::files::{self, Digest};
use crate::hashing::Hasher;
use crate::output_store::{Entry, OutputStore};
use crate::producers;
use crate::report::Reporter;
use crate::snapshot::{Results, Snapshot};
use crate::state::Record;

pub struct Workspace<'a> {
    pub project: &'a Project,
    pub hasher: Hasher,
    pub reporter: Arc<Reporter>,
    /// Only if the tasks file turns it on.
    pub output_store: Option<OutputStore>,
    /// Tasks that run even when they are up to date.
    pub forced: BTreeSet<&'a str>,
}

pub struct StoredOutputs {
    pub key: Digest,
    pub entry: Entry,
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

    /// Reasons to run that do not come from comparing snapshots.
    pub fn standing_reasons(
        &self,
        name: &str,
        task: &Task,
        record: Option<&Record>,
    ) -> Result<Vec<Reason>, Error> {
        let mut reasons = Vec::new();
        if self.forced.contains(name) {
            reasons.push(Reason::Forced);
        }
        if task.always {
            reasons.push(Reason::AlwaysRuns);
        }
        let missing = self.missing_outputs(task)?;
        if let Some(record) = record.filter(|_| task.verify_outputs && missing.is_empty()) {
            reasons.extend(self.outputs_reason(task, record)?);
        }
        reasons.extend(missing.into_iter().map(Reason::OutputMissing));
        Ok(reasons)
    }

    fn outputs_reason(&self, task: &Task, record: &Record) -> Result<Option<Reason>, Error> {
        let Some(recorded) = &record.outputs else { return Ok(Some(Reason::OutputsNotRecorded)) };
        let is_changed = self.hasher.hash_outputs(&task.outputs)? != *recorded;
        Ok(is_changed.then_some(Reason::OutputsChanged))
    }

    /// Looks for stored outputs that make running the task unnecessary.
    pub fn find_stored(
        &self,
        name: &str,
        task: &Task,
        snapshot: &Snapshot,
        reasons: &[Reason],
    ) -> Result<Option<StoredOutputs>, Error> {
        let Some(store) = self.output_store.as_ref().filter(|_| task.is_cacheable()) else { return Ok(None) };
        if reasons.contains(&Reason::Forced) || snapshot.has_unknown_dependencies() {
            return Ok(None);
        }
        let key = OutputStore::key(name, task, snapshot)?;
        Ok(store.find(&key, task).map(|entry| StoredOutputs { key, entry }))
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
