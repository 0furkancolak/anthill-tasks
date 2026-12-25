//! What a task looks like right now, in a form that can be stored and compared.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::os::unix::ffi::OsStrExt;

use serde::{Deserialize, Serialize};

use crate::config::{Project, Task};
use crate::error::Error;
use crate::files::{self, Digest};
use crate::workspace::Workspace;
use crate::{graph, project_path};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub commands: Digest,
    pub inputs: BTreeMap<String, Digest>,
    pub dependencies: BTreeMap<String, TaskResult>,
    /// Hashes of the values, which may be secret. Absent in records of older versions.
    #[serde(default)]
    pub environment: BTreeMap<String, Digest>,
    #[serde(default)]
    pub variables: BTreeMap<String, Digest>,
}

/// What the dependents of a task need to know about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskResult {
    /// Identifies the commands, inputs and dependencies of the task.
    pub fingerprint: Digest,
    /// `None` in a dry run when the task would have to run first.
    pub outputs: Option<Digest>,
}

impl TaskResult {
    /// For a task that does not concern this computer.
    pub fn excluded() -> Self {
        let nothing = files::hash_fields(["excluded"]);
        Self { fingerprint: nothing.clone(), outputs: Some(nothing) }
    }
}

pub type Results = BTreeMap<String, TaskResult>;

impl Snapshot {
    /// `pending_outputs` are paths that a dry run cannot rely on because an earlier task may rewrite them.
    pub fn take(
        workspace: &Workspace<'_>,
        task: &Task,
        results: &Results,
        pending_outputs: &[String],
    ) -> Result<Self, Error> {
        let inputs = hash_inputs(workspace, task, pending_outputs)?;
        let dependencies = task
            .dependencies
            .iter()
            .filter_map(|name| results.get(name).map(|result| (name.clone(), result.clone())))
            .collect();
        Ok(Self {
            commands: files::hash_fields(&task.commands),
            inputs,
            dependencies,
            environment: hash_environment(&task.environment),
            variables: hash_variables(task),
        })
    }

    /// True in a dry run if a dependency would have to run first.
    pub fn has_unknown_dependencies(&self) -> bool {
        self.dependencies.values().any(|result| result.outputs.is_none())
    }

    /// Leaves out everything produced by earlier tasks, so that it is known before they run.
    /// Changes in those files reach the dependents through `TaskResult::outputs`.
    pub fn fingerprint(&self, project: &Project, name: &str) -> Digest {
        let produced = upstream_outputs(project, name);
        let mut fields = vec!["commands", &self.commands];
        for (path, digest) in &self.inputs {
            if !is_covered(path, &produced) {
                fields.extend(["input", path, digest]);
            }
        }
        for (dependency, result) in &self.dependencies {
            fields.extend(["dependency", dependency, &result.fingerprint]);
        }
        for (variable, digest) in &self.environment {
            fields.extend(["environment", variable, digest]);
        }
        for (variable, digest) in &self.variables {
            fields.extend(["variable", variable, digest]);
        }
        files::hash_fields(fields)
    }
}

pub fn is_covered(path: &str, outputs: &[String]) -> bool {
    outputs.iter().any(|output| project_path::is_within(path, output))
}

fn upstream_outputs(project: &Project, name: &str) -> Vec<String> {
    graph::upstream(&project.tasks, name)
        .into_iter()
        .filter_map(|dependency| project.tasks.get(dependency))
        .flat_map(|task| task.outputs.iter().cloned())
        .collect()
}

fn hash_environment(names: &[String]) -> BTreeMap<String, Digest> {
    let hash = |name: &String| match env::var_os(name) {
        Some(value) => files::hash_fields([b"set", value.as_bytes()]),
        None => files::hash_fields(["unset"]),
    };
    names.iter().map(|name| (name.clone(), hash(name))).collect()
}

fn hash_variables(task: &Task) -> BTreeMap<String, Digest> {
    let hash = |(name, value): (&String, &Option<String>)| {
        value.as_ref().map(|value| (name.clone(), files::hash_fields([value])))
    };
    task.variables.iter().filter_map(hash).collect()
}

fn hash_inputs(
    workspace: &Workspace<'_>,
    task: &Task,
    pending_outputs: &[String],
) -> Result<BTreeMap<String, Digest>, Error> {
    let mut paths = BTreeSet::new();
    for pattern in &task.inputs {
        match files::expand_input(workspace.root(), pattern)? {
            Some(files) => paths.extend(files),
            None if pending_outputs.iter().any(|output| project_path::overlaps(output, pattern)) => {}
            None => return Err(Error::new(format!("input '{pattern}' does not exist"))),
        }
    }
    paths
        .into_iter()
        .filter(|path| !is_covered(path, pending_outputs))
        .map(|path| workspace.hasher.hash_file(&path).map(|digest| (path, digest)))
        .collect()
}
